//! Linux implementation of Game Launcher Boost: nice/ionice/affinity based process
//! containment, power-profile switching, flat mouse profile and shader cache cleanup.

use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use sysinfo::{ProcessRefreshKind, ProcessesToUpdate};

use super::{
    classify_cpu_topology, clean_old_files_in_dir, read_system_telemetry, runtime_mutex,
    sys_monitor_mutex, CpuTopologyData, OptimizerRuntime, RawCpuSetEntry, TOPOLOGY_CACHE,
};
use crate::models::{BoostSettings, BoostStatus, CacheCleanResult};

const GAME_NICE: i32 = -5;
const BG_NICE: i32 = 10;
const IOPRIO_WHO_PROCESS: i32 = 1;
const IOPRIO_CLASS_IDLE: i32 = 3;
const IOPRIO_CLASS_BE: i32 = 2;

static SAVED_ACCEL_PROFILE: Mutex<Option<String>> = Mutex::new(None);

fn run_capture(bin: &str, args: &[&str]) -> Option<String> {
    let out = Command::new(bin)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn run_ok(bin: &str, args: &[&str]) -> bool {
    Command::new(bin)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/* ---------------------------- CPU topology ---------------------------- */

fn read_trim(path: &str) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

fn parse_cpu_list(list: &str) -> Vec<u32> {
    let mut out = Vec::new();
    for part in list.split(',') {
        let part = part.trim();
        if let Some((a, b)) = part.split_once('-') {
            if let (Ok(a), Ok(b)) = (a.parse::<u32>(), b.parse::<u32>()) {
                out.extend(a..=b);
            }
        } else if let Ok(v) = part.parse::<u32>() {
            out.push(v);
        }
    }
    out
}

pub fn detect_cpu_topology() -> &'static CpuTopologyData {
    TOPOLOGY_CACHE.get_or_init(|| {
        let online = read_trim("/sys/devices/system/cpu/online")
            .map(|s| parse_cpu_list(&s))
            .unwrap_or_default();
        let p_cores: HashSet<u32> = read_trim("/sys/devices/cpu_core/cpus")
            .map(|s| parse_cpu_list(&s).into_iter().collect())
            .unwrap_or_default();
        let e_cores: HashSet<u32> = read_trim("/sys/devices/cpu_atom/cpus")
            .map(|s| parse_cpu_list(&s).into_iter().collect())
            .unwrap_or_default();

        // L3 groups keyed by their first cpu so each shared cache gets one index
        let mut l3_groups: Vec<String> = Vec::new();
        let mut entries = Vec::new();
        for cpu in online {
            let base = format!("/sys/devices/system/cpu/cpu{cpu}");
            let core_id = read_trim(&format!("{base}/topology/core_id"))
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(cpu);
            let l3 = read_trim(&format!("{base}/cache/index3/shared_cpu_list")).unwrap_or_default();
            let l3_idx = match l3_groups.iter().position(|g| *g == l3) {
                Some(i) => i,
                None => {
                    l3_groups.push(l3);
                    l3_groups.len() - 1
                }
            };
            let eff_class = if !e_cores.is_empty() && e_cores.contains(&cpu) {
                0
            } else if !p_cores.is_empty() && p_cores.contains(&cpu) {
                1
            } else {
                0
            };
            entries.push(RawCpuSetEntry {
                id: cpu,
                core_index: core_id.min(255) as u8,
                l3_index: l3_idx.min(255) as u8,
                eff_class,
            });
        }
        classify_cpu_topology(&entries)
    })
}

/* ------------------------- process primitives ------------------------- */

fn set_nice(pid: u32, nice: i32) -> bool {
    unsafe { libc::setpriority(libc::PRIO_PROCESS, pid as libc::id_t, nice) == 0 }
}

fn set_ioprio(pid: u32, class: i32, level: i32) -> bool {
    let value = (class << 13) | level;
    unsafe { libc::syscall(libc::SYS_ioprio_set, IOPRIO_WHO_PROCESS, pid as i32, value) == 0 }
}

fn set_affinity(pid: u32, cpus: Option<&[u32]>) -> bool {
    unsafe {
        let mut set: libc::cpu_set_t = std::mem::zeroed();
        match cpus {
            Some(list) if !list.is_empty() => {
                for &c in list {
                    if (c as usize) < libc::CPU_SETSIZE as usize {
                        libc::CPU_SET(c as usize, &mut set);
                    }
                }
            }
            _ => {
                let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
                for c in 0..n.min(libc::CPU_SETSIZE as usize) {
                    libc::CPU_SET(c, &mut set);
                }
            }
        }
        libc::sched_setaffinity(pid as libc::pid_t, std::mem::size_of::<libc::cpu_set_t>(), &set) == 0
    }
}

fn is_protected_process(name: &str) -> bool {
    let n = name.trim().to_ascii_lowercase();
    n.starts_with("kworker")
        || n.starts_with("game-launcher")
        || n.starts_with("kuro")
        || n.starts_with("steam-launcher")
        || matches!(
            n.as_str(),
            "systemd"
                | "init"
                | "xorg"
                | "xwayland"
                | "pipewire"
                | "pipewire-pulse"
                | "wireplumber"
                | "pulseaudio"
                | "dbus-daemon"
                | "dbus-broker"
                | "networkmanager"
                | "kwin_x11"
                | "kwin_wayland"
                | "gnome-shell"
                | "mutter"
                | "plasmashell"
                | "sddm"
                | "gdm"
                | "gdm3"
                | "lightdm"
                | "hyprland"
                | "sway"
                | "niri"
                | "picom"
                | "discord"
                | "vesktop"
                | "obs"
                | "ffmpeg"
                | "steam"
                | "gamemoded"
                | "gamescope"
                | "gamescope-wl"
        )
}

fn is_throttlable_background_app(name: &str) -> bool {
    let n = name.trim().to_ascii_lowercase();
    let n = n.trim_end_matches(".exe");
    matches!(
        n,
        "chrome"
            | "chromium"
            | "google-chrome"
            | "msedge"
            | "firefox"
            | "firefox-bin"
            | "opera"
            | "brave"
            | "brave-browser"
            | "vivaldi-bin"
            | "spotify"
            | "steamwebhelper"
            | "epicwebhelper"
            | "heroic"
            | "lutris"
            | "teams"
            | "teams-for-linux"
            | "slack"
            | "onedrive"
            | "dropbox"
            | "nextcloud"
            | "thunderbird"
            | "electron"
            | "code"
            | "wallpaper32"
            | "wallpaper64"
            | "lively"
            | "tracker-miner-fs-3"
            | "baloo_file"
            | "baloo_file_extractor"
            | "akonadi_indexing_agent"
    )
}

/* ------------------------ power profile / input ------------------------ */

fn current_power_profile() -> String {
    if let Some(p) = run_capture("powerprofilesctl", &["get"]) {
        if !p.is_empty() {
            return p;
        }
    }
    read_trim("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor").unwrap_or_else(|| "Standard".to_string())
}

fn switch_to_performance_power(saved: &mut Option<String>) {
    let Some(prev) = run_capture("powerprofilesctl", &["get"]) else {
        return;
    };
    if prev == "performance" {
        return;
    }
    if run_ok("powerprofilesctl", &["set", "performance"]) && saved.is_none() {
        *saved = Some(prev);
    }
}

fn restore_power_profile(prev: &str) {
    let _ = run_ok("powerprofilesctl", &["set", prev]);
}

fn mouse_accel_disabled() -> bool {
    run_capture("gsettings", &["get", "org.gnome.desktop.peripherals.mouse", "accel-profile"])
        .map(|s| s.contains("flat"))
        .unwrap_or(false)
}

fn set_mouse_accel_disabled(disable: bool) {
    const SCHEMA: &str = "org.gnome.desktop.peripherals.mouse";
    let mut saved = SAVED_ACCEL_PROFILE.lock().unwrap_or_else(|e| e.into_inner());
    if disable {
        if saved.is_none() {
            if let Some(cur) = run_capture("gsettings", &["get", SCHEMA, "accel-profile"]) {
                *saved = Some(cur.trim_matches('\'').to_string());
            }
        }
        let _ = run_ok("gsettings", &["set", SCHEMA, "accel-profile", "flat"]);
    } else if let Some(prev) = saved.take() {
        let _ = run_ok("gsettings", &["set", SCHEMA, "accel-profile", &prev]);
    }
}

fn trim_background_ram_mb() -> u64 {
    // Dropping the page cache needs root; harmless no-op for regular users.
    let before = {
        let mut sys = sys_monitor_mutex().lock().unwrap_or_else(|e| e.into_inner());
        sys.refresh_memory();
        sys.available_memory()
    };
    if fs::write("/proc/sys/vm/drop_caches", "1").is_err() {
        return 0;
    }
    let mut sys = sys_monitor_mutex().lock().unwrap_or_else(|e| e.into_inner());
    sys.refresh_memory();
    sys.available_memory().saturating_sub(before) / (1024 * 1024)
}

/* ------------------------------ containment ---------------------------- */

fn boost_game_pid(rt: &mut OptimizerRuntime, settings: &BoostSettings, pid: u32) {
    if settings.high_cpu_priority && !rt.boosted_pids.contains(&pid) {
        let ok = set_nice(pid, GAME_NICE) || set_nice(pid, -1);
        let _ = set_ioprio(pid, IOPRIO_CLASS_BE, 0);
        if ok {
            rt.boosted_pids.insert(pid);
        }
    }
    let topology = detect_cpu_topology();
    if settings.cpu_sets_optimization
        && !topology.game_cpu_sets.is_empty()
        && !rt.cpu_set_pids.contains(&pid)
        && set_affinity(pid, Some(&topology.game_cpu_sets))
    {
        rt.cpu_set_pids.insert(pid);
    }
}

fn apply_background_containment(
    rt: &mut OptimizerRuntime,
    settings: &BoostSettings,
    game_pids: &HashSet<u32>,
) {
    let self_pid = std::process::id();
    let topology = detect_cpu_topology();
    let logical = topology.summary.logical_threads.max(1) as f32;
    let cpu_threshold = if settings.realtime_boost { 4.5 } else { 6.0 };

    let mut sys = sys_monitor_mutex().lock().unwrap_or_else(|e| e.into_inner());
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_cpu());

    for (pid, proc_info) in sys.processes() {
        let raw_pid = pid.as_u32();
        if raw_pid <= 2 || raw_pid == self_pid || game_pids.contains(&raw_pid) {
            continue;
        }
        let name = proc_info.name().to_string_lossy().to_string();
        if is_protected_process(&name) {
            continue;
        }
        let known_hog = is_throttlable_background_app(&name);
        let cpu_total_pct = proc_info.cpu_usage() / logical;
        let spike = settings.pro_balance_dynamic && cpu_total_pct >= cpu_threshold;
        if !((settings.throttle_background_apps && known_hog) || spike) {
            continue;
        }
        if spike && !known_hog {
            rt.pro_balance_caught.insert(raw_pid);
        }
        if !rt.throttled_pids.contains(&raw_pid) && set_nice(raw_pid, BG_NICE) {
            rt.throttled_pids.insert(raw_pid);
            rt.contained_names.insert(name.clone());
        }
        if settings.eco_qos_background
            && !rt.eco_qos_pids.contains(&raw_pid)
            && set_ioprio(raw_pid, IOPRIO_CLASS_IDLE, 0)
        {
            rt.eco_qos_pids.insert(raw_pid);
            rt.contained_names.insert(name.clone());
        }
        if settings.cpu_sets_optimization
            && !topology.bg_cpu_sets.is_empty()
            && !rt.cpu_set_pids.contains(&raw_pid)
            && set_affinity(raw_pid, Some(&topology.bg_cpu_sets))
        {
            rt.cpu_set_pids.insert(raw_pid);
        }
    }
}

/* -------------------------------- status ------------------------------- */

fn compute_optimization_score(power: &str, ram_available_gb: f32, ram_used_pct: f32, active: bool, accel_off: bool) -> u32 {
    let mut score = 20u32;
    let p = power.to_ascii_lowercase();
    score += if p.contains("performance") { 25 } else { 10 };
    if ram_available_gb >= 4.0 || ram_used_pct < 75.0 {
        score += 20;
    } else if ram_available_gb >= 2.0 {
        score += 10;
    }
    if accel_off {
        score += 10;
    }
    if active {
        score += 25;
    }
    score.min(100)
}

fn build_status_snapshot(rt: &OptimizerRuntime) -> BoostStatus {
    let (ram_used_pct, ram_available_gb, ram_total_gb, cpu_usage_pct) = read_system_telemetry();
    let power_plan_name = current_power_profile();
    let accel_off = mouse_accel_disabled();
    let topology = detect_cpu_topology();
    let score = compute_optimization_score(&power_plan_name, ram_available_gb, ram_used_pct, rt.active, accel_off);
    BoostStatus {
        active: rt.active,
        boosted_game: rt.boosted_game.clone(),
        ram_freed_mb: rt.ram_freed_mb,
        ram_used_pct,
        ram_available_gb,
        ram_total_gb,
        cpu_usage_pct,
        power_plan_name: power_plan_name.clone(),
        boosted_pids_count: rt.boosted_pids.len(),
        throttled_apps_count: rt.throttled_pids.len(),
        game_mode_enabled: rt.active || power_plan_name.eq_ignore_ascii_case("performance"),
        hags_enabled: false,
        last_boost_summary: rt.last_boost_summary.clone(),
        optimization_score: score,
        timer_resolution_ms: 1.0,
        timer_boost_active: false,
        direct_flip_enabled: false,
        mouse_accel_disabled: accel_off,
        eco_qos_apps_count: rt.eco_qos_pids.len(),
        pro_balance_caught_count: rt.pro_balance_caught.len(),
        cpu_topology: topology.summary.clone(),
        contained_apps: rt.contained_names.iter().take(8).cloned().collect(),
        realtime_loop_active: rt.realtime_loop_active,
        realtime_ticks: rt.realtime_ticks,
        foreground_boosted_app: rt.foreground_boosted_app.clone(),
    }
}

pub fn get_boost_status() -> BoostStatus {
    let guard = runtime_mutex().lock().unwrap_or_else(|e| e.into_inner());
    build_status_snapshot(&guard)
}

pub fn apply_windows_baseline_tweaks(settings: &BoostSettings) -> BoostStatus {
    if settings.disable_mouse_accel {
        set_mouse_accel_disabled(true);
    }
    let mut guard = runtime_mutex().lock().unwrap_or_else(|e| e.into_inner());
    guard.last_boost_summary = "Configuration Linux Gaming appliquée".to_string();
    build_status_snapshot(&guard)
}

pub fn activate_boost_for_launch(settings: &BoostSettings, game_name: &str, _exe_path: Option<&str>) -> BoostStatus {
    if settings.disable_mouse_accel {
        set_mouse_accel_disabled(true);
    }
    let freed = if settings.trim_ram_on_launch { trim_background_ram_mb() } else { 0 };

    let mut guard = runtime_mutex().lock().unwrap_or_else(|e| e.into_inner());
    if settings.high_performance_power {
        switch_to_performance_power(&mut guard.saved_power_guid);
    }
    guard.ram_freed_mb = guard.ram_freed_mb.saturating_add(freed);
    if settings.trim_ram_on_launch {
        guard.last_ram_trim_at = Some(Instant::now());
    }
    apply_background_containment(&mut guard, settings, &HashSet::new());

    guard.active = true;
    guard.boosted_game = Some(game_name.to_string());
    guard.last_boost_summary = format!(
        "{game_name} · +{freed} Mo RAM · {} app(s) contenues",
        guard.throttled_pids.len().max(guard.eco_qos_pids.len())
    );
    build_status_snapshot(&guard)
}

pub fn maintain_boost_for_running_game(
    settings: &BoostSettings,
    game_name: &str,
    game_pids: &[u32],
    _exe_path: Option<&str>,
) {
    let mut guard = runtime_mutex().lock().unwrap_or_else(|e| e.into_inner());
    let first = !guard.active;
    if first {
        if settings.disable_mouse_accel {
            set_mouse_accel_disabled(true);
        }
        if settings.high_performance_power {
            switch_to_performance_power(&mut guard.saved_power_guid);
        }
    }

    if settings.trim_ram_on_launch {
        let cooldown_ok = guard
            .last_ram_trim_at
            .map(|t| t.elapsed() >= Duration::from_secs(60))
            .unwrap_or(true);
        let avail_mb = {
            let mut sys = sys_monitor_mutex().lock().unwrap_or_else(|e| e.into_inner());
            sys.refresh_memory();
            sys.available_memory() / (1024 * 1024)
        };
        if (first && guard.last_ram_trim_at.is_none()) || (cooldown_ok && avail_mb < 2048) {
            let freed = trim_background_ram_mb();
            guard.ram_freed_mb = guard.ram_freed_mb.saturating_add(freed);
            guard.last_ram_trim_at = Some(Instant::now());
        }
    }

    let game_set: HashSet<u32> = game_pids.iter().copied().collect();
    for &pid in game_pids {
        boost_game_pid(&mut guard, settings, pid);
    }
    apply_background_containment(&mut guard, settings, &game_set);

    guard.active = true;
    guard.boosted_game = Some(game_name.to_string());
    if first || guard.last_boost_summary.is_empty() {
        guard.last_boost_summary = format!(
            "{game_name} · {} processus Haute · {} app(s) contenues",
            guard.boosted_pids.len(),
            guard.throttled_pids.len().max(guard.eco_qos_pids.len())
        );
    }
}

pub fn restore_after_game() -> BoostStatus {
    let mut guard = runtime_mutex().lock().unwrap_or_else(|e| e.into_inner());
    let had_active = guard.active
        || guard.saved_power_guid.is_some()
        || !guard.throttled_pids.is_empty()
        || !guard.eco_qos_pids.is_empty()
        || !guard.cpu_set_pids.is_empty()
        || !guard.boosted_pids.is_empty();

    if let Some(prev) = guard.saved_power_guid.take() {
        restore_power_profile(&prev);
    }
    set_mouse_accel_disabled(false);

    for pid in guard.throttled_pids.drain().collect::<Vec<_>>() {
        let _ = set_nice(pid, 0);
    }
    for pid in guard.eco_qos_pids.drain().collect::<Vec<_>>() {
        let _ = set_ioprio(pid, IOPRIO_CLASS_BE, 4);
    }
    for pid in guard.cpu_set_pids.drain().collect::<Vec<_>>() {
        let _ = set_affinity(pid, None);
    }
    // Game processes were raised; best effort to reset (lowering priority is always allowed)
    for pid in guard.boosted_pids.drain().collect::<Vec<_>>() {
        let _ = set_nice(pid, 0);
    }

    guard.pro_balance_caught.clear();
    guard.contained_names = BTreeSet::new();
    guard.active = false;
    guard.boosted_game = None;
    guard.foreground_boosted_app = None;
    guard.realtime_loop_active = false;
    guard.realtime_baseline_applied = false;
    guard.ram_freed_mb = 0;
    guard.last_ram_trim_at = None;
    if had_active {
        guard.last_boost_summary = "Système restauré à l'état normal après fermeture".to_string();
    }
    build_status_snapshot(&guard)
}

/* ------------------------- realtime boost daemon ----------------------- */

fn detect_foreground_pid_and_name() -> Option<(u32, String)> {
    let pid: u32 = if let Some(s) = run_capture("xdotool", &["getactivewindow", "getwindowpid"]) {
        s.parse().ok()?
    } else {
        let root = run_capture("xprop", &["-root", "_NET_ACTIVE_WINDOW"])?;
        let wid = root.split_whitespace().last()?.to_string();
        let prop = run_capture("xprop", &["-id", &wid, "_NET_WM_PID"])?;
        prop.split('=').nth(1)?.trim().parse().ok()?
    };
    let name = fs::read_to_string(format!("/proc/{pid}/comm")).ok()?.trim().to_string();
    Some((pid, name))
}

fn realtime_boost_tick(settings: &BoostSettings) {
    let fg = detect_foreground_pid_and_name().filter(|(_, name)| {
        !is_protected_process(name) && !is_throttlable_background_app(name)
    });

    let mut guard = runtime_mutex().lock().unwrap_or_else(|e| e.into_inner());
    if !guard.realtime_baseline_applied {
        if settings.disable_mouse_accel {
            set_mouse_accel_disabled(true);
        }
        if settings.high_performance_power {
            switch_to_performance_power(&mut guard.saved_power_guid);
        }
        guard.realtime_baseline_applied = true;
    }
    guard.realtime_loop_active = true;
    guard.active = true;
    guard.realtime_ticks = guard.realtime_ticks.saturating_add(1);

    let mut protected: HashSet<u32> = guard.boosted_pids.iter().copied().collect();
    if let Some((pid, ref name)) = fg {
        protected.insert(pid);
        guard.foreground_boosted_app = Some(name.clone());
        boost_game_pid(&mut guard, settings, pid);
    } else {
        guard.foreground_boosted_app = None;
    }

    apply_background_containment(&mut guard, settings, &protected);

    if settings.trim_ram_on_launch {
        let due = guard
            .last_ram_trim_at
            .map(|t| t.elapsed() >= Duration::from_secs(30))
            .unwrap_or(true);
        if due {
            let low = {
                let mut sys = sys_monitor_mutex().lock().unwrap_or_else(|e| e.into_inner());
                sys.refresh_memory();
                let total = sys.total_memory().max(1);
                let avail = sys.available_memory();
                avail / (1024 * 1024) < 2560 || ((total - avail.min(total)) as f32 / total as f32) * 100.0 > 82.0
            };
            if low {
                drop(guard);
                let freed = trim_background_ram_mb();
                let mut g2 = runtime_mutex().lock().unwrap_or_else(|e| e.into_inner());
                g2.ram_freed_mb = g2.ram_freed_mb.saturating_add(freed);
                g2.last_ram_trim_at = Some(Instant::now());
                return;
            }
        }
    }

    if guard.realtime_ticks % 2 == 1 {
        let label = guard
            .boosted_game
            .clone()
            .or_else(|| guard.foreground_boosted_app.clone())
            .unwrap_or_else(|| "Système".to_string());
        guard.last_boost_summary = format!(
            "Temps réel #{} · Focus: {label} · {} app(s) contenues",
            guard.realtime_ticks,
            guard.throttled_pids.len().max(guard.eco_qos_pids.len())
        );
    }
}

pub fn start_realtime_boost_daemon(app: tauri::AppHandle) {
    std::thread::spawn(move || loop {
        let settings = crate::storage::load_settings(&app);
        if settings.boost.realtime_boost {
            realtime_boost_tick(&settings.boost);
            std::thread::sleep(Duration::from_millis(1500));
        } else {
            let should_restore = {
                let mut guard = runtime_mutex().lock().unwrap_or_else(|e| e.into_inner());
                let was_rt = guard.realtime_loop_active;
                guard.realtime_loop_active = false;
                guard.foreground_boosted_app = None;
                guard.realtime_baseline_applied = false;
                was_rt && guard.boosted_game.is_none()
            };
            if should_restore {
                let _ = restore_after_game();
            }
            std::thread::sleep(Duration::from_millis(2000));
        }
    });
}

/* ------------------------------ cache cleaner -------------------------- */

pub fn clean_shader_and_temp_cache() -> CacheCleanResult {
    let min_age = Duration::from_secs(30 * 60);
    let mut total_files = 0u64;
    let mut total_bytes = 0u64;
    let mut sources_cleaned = Vec::new();

    let home = std::env::var_os("HOME").map(PathBuf::from);
    let cache = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| home.as_ref().map(|h| h.join(".cache")));

    let mut targets: Vec<(&'static str, PathBuf)> = Vec::new();
    if let Some(c) = &cache {
        targets.push(("Mesa Shader Cache", c.join("mesa_shader_cache")));
        targets.push(("Mesa Shader Cache DB", c.join("mesa_shader_cache_db")));
        targets.push(("RADV Cache", c.join("radv_builtin_shaders")));
        targets.push(("NVIDIA GLCache", c.join("nvidia/GLCache")));
        targets.push(("NVIDIA DXCache", c.join("nvidia/DXCache")));
        targets.push(("AMD GLCache", c.join("AMD/GLCache")));
        targets.push(("AMD DxCache", c.join("AMD/DxCache")));
        targets.push(("DXVK State Cache", c.join("dxvk")));
    }
    if let Some(h) = &home {
        targets.push(("NVIDIA GLCache (legacy)", h.join(".nv/GLCache")));
    }

    for (label, path) in targets {
        if !path.exists() {
            continue;
        }
        let (f, b) = clean_old_files_in_dir(&path, min_age, 0);
        if f > 0 {
            total_files = total_files.saturating_add(f);
            total_bytes = total_bytes.saturating_add(b);
            sources_cleaned.push(label.to_string());
        }
    }

    CacheCleanResult {
        files_removed: total_files,
        freed_mb: ((total_bytes as f64 / (1024.0 * 1024.0)) * 10.0).round() / 10.0,
        sources_cleaned,
    }
}
