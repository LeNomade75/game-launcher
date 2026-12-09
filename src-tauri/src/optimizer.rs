use std::collections::{BTreeSet, HashSet};
use std::fs;
#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;
#[cfg(target_os = "windows")]
use std::path::{Path, PathBuf};
#[cfg(not(target_os = "windows"))]
use std::path::Path;
#[cfg(target_os = "windows")]
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
#[cfg(target_os = "windows")]
use sysinfo::{
    CpuRefreshKind, MemoryRefreshKind, Pid, ProcessRefreshKind, ProcessesToUpdate, RefreshKind,
    System, UpdateKind,
};
#[cfg(not(target_os = "windows"))]
use sysinfo::{
    CpuRefreshKind, MemoryRefreshKind, ProcessRefreshKind, ProcessesToUpdate, RefreshKind,
    System,
};
#[cfg(target_os = "windows")]
use windows::Win32::Foundation::{CloseHandle, HANDLE};
#[cfg(target_os = "windows")]
use windows::Win32::System::ProcessStatus::K32EmptyWorkingSet;
#[cfg(target_os = "windows")]
use windows::Win32::System::SystemInformation::{
    GetSystemCpuSetInformation, SYSTEM_CPU_SET_INFORMATION,
};
#[cfg(target_os = "windows")]
use windows::Win32::System::Threading::{
    OpenProcess, ProcessPowerThrottling, SetPriorityClass, SetProcessDefaultCpuSets,
    SetProcessInformation, BELOW_NORMAL_PRIORITY_CLASS, HIGH_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS,
    PROCESS_CREATION_FLAGS, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
    PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_INFORMATION, PROCESS_SET_QUOTA,
};
#[cfg(target_os = "windows")]
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowThreadProcessId, SystemParametersInfoW, SPIF_SENDCHANGE,
    SPIF_UPDATEINIFILE, SPI_GETMOUSE, SPI_SETMOUSE,
};
#[cfg(target_os = "windows")]
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
#[cfg(target_os = "windows")]
use winreg::RegKey;

#[cfg_attr(target_os = "linux", allow(unused_imports))]
use crate::models::{BoostSettings, BoostStatus, CacheCleanResult, CpuTopologySummary};

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;
#[cfg(target_os = "windows")]
const GUID_ULTIMATE_PERF: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";
#[cfg(target_os = "windows")]
const GUID_HIGH_PERF: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";

#[cfg(target_os = "windows")]
#[link(name = "ntdll")]
extern "system" {
    fn NtQueryTimerResolution(
        minimum_resolution: *mut u32,
        maximum_resolution: *mut u32,
        current_resolution: *mut u32,
    ) -> i32;
    fn NtSetTimerResolution(
        desired_resolution: u32,
        set_resolution: u8,
        current_resolution: *mut u32,
    ) -> i32;
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
#[derive(Clone, Debug)]
pub struct RawCpuSetEntry {
    pub id: u32,
    pub core_index: u8,
    pub l3_index: u8,
    pub eff_class: u8,
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
#[derive(Clone, Debug)]
pub struct CpuTopologyData {
    pub summary: CpuTopologySummary,
    pub game_cpu_sets: Vec<u32>,
    pub bg_cpu_sets: Vec<u32>,
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
#[derive(Clone, Copy)]
enum EcoQosMode {
    Enable,
    Disable,
    Default,
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
#[derive(Default)]
struct OptimizerRuntime {
    active: bool,
    boosted_game: Option<String>,
    saved_power_guid: Option<String>,
    boosted_pids: HashSet<u32>,
    throttled_pids: HashSet<u32>,
    eco_qos_pids: HashSet<u32>,
    cpu_set_pids: HashSet<u32>,
    pro_balance_caught: HashSet<u32>,
    contained_names: BTreeSet<String>,
    ram_freed_mb: u64,
    last_ram_trim_at: Option<Instant>,
    timer_boost_active: bool,
    realtime_loop_active: bool,
    realtime_ticks: u64,
    realtime_baseline_applied: bool,
    foreground_boosted_app: Option<String>,
    last_boost_summary: String,
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
static OPT_STATE: OnceLock<Mutex<OptimizerRuntime>> = OnceLock::new();
static TOPOLOGY_CACHE: OnceLock<CpuTopologyData> = OnceLock::new();
static SYS_MONITOR: OnceLock<Mutex<System>> = OnceLock::new();

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn runtime_mutex() -> &'static Mutex<OptimizerRuntime> {
    OPT_STATE.get_or_init(|| Mutex::new(OptimizerRuntime::default()))
}

fn sys_monitor_mutex() -> &'static Mutex<System> {
    SYS_MONITOR.get_or_init(|| {
        let mut sys = System::new_with_specifics(
            RefreshKind::nothing()
                .with_memory(MemoryRefreshKind::everything())
                .with_cpu(CpuRefreshKind::everything())
                .with_processes(ProcessRefreshKind::nothing().with_cpu()),
        );
        std::thread::sleep(Duration::from_millis(80));
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_cpu(),
        );
        Mutex::new(sys)
    })
}

/* -------------------------------------------------------------------------
   CPU Topology Detection (Intel P/E Hybrid & AMD Multi-CCD L3 awareness)
   ------------------------------------------------------------------------- */

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn classify_cpu_topology(entries: &[RawCpuSetEntry]) -> CpuTopologyData {
    if entries.is_empty() {
        let logical = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(8);
        return CpuTopologyData {
            summary: CpuTopologySummary {
                architecture_kind: "monolithic".to_string(),
                label: format!("{logical} threads"),
                physical_cores: logical,
                logical_threads: logical,
                p_core_threads: logical,
                e_core_threads: 0,
                l3_clusters: 1,
            },
            game_cpu_sets: Vec::new(),
            bg_cpu_sets: Vec::new(),
        };
    }

    let logical_threads = entries.len();
    let unique_cores: BTreeSet<u8> = entries.iter().map(|e| e.core_index).collect();
    let physical_cores = unique_cores.len().max(1);
    let eff_classes: BTreeSet<u8> = entries.iter().map(|e| e.eff_class).collect();
    let l3_clusters: BTreeSet<u8> = entries.iter().map(|e| e.l3_index).collect();

    if eff_classes.len() > 1 {
        let max_eff = *eff_classes.iter().max().unwrap_or(&1);
        let game_cpu_sets: Vec<u32> = entries
            .iter()
            .filter(|e| e.eff_class == max_eff)
            .map(|e| e.id)
            .collect();
        let bg_cpu_sets: Vec<u32> = entries
            .iter()
            .filter(|e| e.eff_class < max_eff)
            .map(|e| e.id)
            .collect();
        let p_cores = entries
            .iter()
            .filter(|e| e.eff_class == max_eff)
            .map(|e| e.core_index)
            .collect::<BTreeSet<_>>()
            .len();
        let e_cores = entries
            .iter()
            .filter(|e| e.eff_class < max_eff)
            .map(|e| e.core_index)
            .collect::<BTreeSet<_>>()
            .len();

        return CpuTopologyData {
            summary: CpuTopologySummary {
                architecture_kind: "hybrid".to_string(),
                label: format!("Hybride · {p_cores} P-Cores + {e_cores} E-Cores"),
                physical_cores,
                logical_threads,
                p_core_threads: game_cpu_sets.len(),
                e_core_threads: bg_cpu_sets.len(),
                l3_clusters: l3_clusters.len().max(1),
            },
            game_cpu_sets,
            bg_cpu_sets,
        };
    }

    if l3_clusters.len() > 1 {
        let primary_l3 = *l3_clusters.iter().min().unwrap_or(&0);
        let game_cpu_sets: Vec<u32> = entries
            .iter()
            .filter(|e| e.l3_index == primary_l3)
            .map(|e| e.id)
            .collect();
        let bg_cpu_sets: Vec<u32> = entries
            .iter()
            .filter(|e| e.l3_index != primary_l3)
            .map(|e| e.id)
            .collect();

        return CpuTopologyData {
            summary: CpuTopologySummary {
                architecture_kind: "multi_ccd".to_string(),
                label: format!(
                    "Multi-CCD · {} clusters L3 ({physical_cores} cœurs)",
                    l3_clusters.len()
                ),
                physical_cores,
                logical_threads,
                p_core_threads: game_cpu_sets.len(),
                e_core_threads: bg_cpu_sets.len(),
                l3_clusters: l3_clusters.len(),
            },
            game_cpu_sets,
            bg_cpu_sets,
        };
    }

    CpuTopologyData {
        summary: CpuTopologySummary {
            architecture_kind: "monolithic".to_string(),
            label: format!("{physical_cores} cœurs / {logical_threads} threads"),
            physical_cores,
            logical_threads,
            p_core_threads: logical_threads,
            e_core_threads: 0,
            l3_clusters: 1,
        },
        game_cpu_sets: Vec::new(),
        bg_cpu_sets: Vec::new(),
    }
}

#[cfg(target_os = "windows")]
pub fn detect_cpu_topology() -> &'static CpuTopologyData {
    TOPOLOGY_CACHE.get_or_init(|| {
        let mut entries = Vec::new();
        unsafe {
            let mut needed = 0u32;
            let _ = GetSystemCpuSetInformation(None, 0, &mut needed, HANDLE::default(), 0);
            if needed > 0 {
                let mut buf = vec![0u8; needed as usize];
                let ok = GetSystemCpuSetInformation(
                    Some(buf.as_mut_ptr() as *mut SYSTEM_CPU_SET_INFORMATION),
                    needed,
                    &mut needed,
                    HANDLE::default(),
                    0,
                );
                if ok.as_bool() {
                    let mut offset = 0usize;
                    let struct_min = std::mem::size_of::<SYSTEM_CPU_SET_INFORMATION>();
                    while offset + struct_min <= needed as usize {
                        let ptr = buf.as_ptr().add(offset) as *const SYSTEM_CPU_SET_INFORMATION;
                        let info = ptr.read_unaligned();
                        if info.Size == 0 {
                            break;
                        }
                        if info.Type.0 == 0 {
                            let cs = info.Anonymous.CpuSet;
                            entries.push(RawCpuSetEntry {
                                id: cs.Id,
                                core_index: cs.CoreIndex,
                                l3_index: cs.LastLevelCacheIndex,
                                eff_class: cs.EfficiencyClass,
                            });
                        }
                        offset += info.Size as usize;
                    }
                }
            }
        }
        classify_cpu_topology(&entries)
    })
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
pub fn detect_cpu_topology() -> &'static CpuTopologyData {
    TOPOLOGY_CACHE.get_or_init(|| {
        let count = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);
        CpuTopologyData {
            summary: CpuTopologySummary {
                architecture_kind: "uniform".to_string(),
                label: format!("{count} threads"),
                physical_cores: count,
                logical_threads: count,
                p_core_threads: count,
                e_core_threads: 0,
                l3_clusters: 1,
            },
            game_cpu_sets: Vec::new(),
            bg_cpu_sets: Vec::new(),
        }
    })
}

/* -------------------------------------------------------------------------
   Power Plan, Timer Resolution & DirectX / Mouse Hardware Tweaks
   ------------------------------------------------------------------------- */

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn parse_powercfg_active_scheme(output: &str) -> Option<(String, String)> {
    let colon_idx = output.find(':')?;
    let rest = output[colon_idx + 1..].trim();
    let guid = rest
        .split_whitespace()
        .find(|tok| tok.len() == 36 && tok.chars().filter(|c| *c == '-').count() == 4)?
        .to_ascii_lowercase();
    let name = if let (Some(open), Some(close)) = (rest.find('('), rest.rfind(')')) {
        if close > open {
            rest[open + 1..close].trim().to_string()
        } else {
            "Personnalisé".to_string()
        }
    } else {
        "Standard".to_string()
    };
    Some((guid, name))
}

#[cfg(target_os = "windows")]
fn get_active_power_scheme() -> (String, String) {
    let out = Command::new("powercfg")
        .arg("/getactivescheme")
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    if let Ok(o) = out {
        let text = String::from_utf8_lossy(&o.stdout);
        if let Some(parsed) = parse_powercfg_active_scheme(&text) {
            return parsed;
        }
    }
    (String::new(), "Équilibré".to_string())
}

#[cfg(target_os = "windows")]
fn set_power_scheme(guid: &str) -> bool {
    if guid.trim().is_empty() {
        return false;
    }
    Command::new("powercfg")
        .args(["/setactive", guid.trim()])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[cfg(target_os = "windows")]
fn switch_to_high_performance_power(saved_guid: &mut Option<String>) {
    let (cur_guid, _) = get_active_power_scheme();
    if !cur_guid.is_empty()
        && cur_guid != GUID_ULTIMATE_PERF
        && cur_guid != GUID_HIGH_PERF
        && saved_guid.is_none()
    {
        *saved_guid = Some(cur_guid);
    }

    if !set_power_scheme(GUID_ULTIMATE_PERF) {
        let _ = set_power_scheme(GUID_HIGH_PERF);
    }
}

#[cfg(target_os = "windows")]
fn query_timer_resolution_ms() -> f32 {
    let mut min_res = 0u32;
    let mut max_res = 0u32;
    let mut cur_res = 0u32;
    let status = unsafe { NtQueryTimerResolution(&mut min_res, &mut max_res, &mut cur_res) };
    if status >= 0 && cur_res > 0 {
        ((cur_res as f32 / 10_000.0) * 100.0).round() / 100.0
    } else {
        15.62
    }
}

#[cfg(target_os = "windows")]
fn enable_high_res_timer() -> bool {
    let mut min_res = 0u32;
    let mut max_res = 0u32;
    let mut cur_res = 0u32;
    unsafe {
        if NtQueryTimerResolution(&mut min_res, &mut max_res, &mut cur_res) < 0 {
            return false;
        }
        let target = max_res.clamp(5000, 10000);
        NtSetTimerResolution(target, 1, &mut cur_res) >= 0
    }
}

#[cfg(target_os = "windows")]
fn release_high_res_timer() {
    let mut cur_res = 0u32;
    unsafe {
        let _ = NtSetTimerResolution(0, 0, &mut cur_res);
    }
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn merge_directx_user_pref(existing: &str, key: &str, value: &str) -> String {
    let mut tokens: Vec<String> = existing
        .split(';')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .filter(|s| {
            let eq = s.split('=').next().unwrap_or("").trim();
            !eq.eq_ignore_ascii_case(key)
        })
        .map(|s| s.to_string())
        .collect();
    tokens.push(format!("{key}={value}"));
    format!("{};", tokens.join(";"))
}

#[cfg(target_os = "windows")]
fn apply_directx_global_directflip() {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok((key, _)) = hkcu.create_subkey(r"Software\Microsoft\DirectX\UserGpuPreferences") {
        let existing = key
            .get_value::<String, _>("DirectXUserGlobalSettings")
            .unwrap_or_default();
        let next = merge_directx_user_pref(&existing, "SwapEffectUpgradeEnable", "1");
        if next != existing {
            let _ = key.set_value("DirectXUserGlobalSettings", &next);
        }
    }
}

#[cfg(target_os = "windows")]
fn register_game_high_perf_gpu(exe_path: &str) {
    let clean = exe_path.trim();
    if clean.is_empty() || !clean.to_ascii_lowercase().ends_with(".exe") {
        return;
    }
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if let Ok((key, _)) = hkcu.create_subkey(r"Software\Microsoft\DirectX\UserGpuPreferences") {
        let existing = key.get_value::<String, _>(clean).unwrap_or_default();
        let next = merge_directx_user_pref(&existing, "GpuPreference", "2");
        if next != existing {
            let _ = key.set_value(clean, &next);
        }
    }
}

#[cfg(target_os = "windows")]
fn read_direct_flip_enabled() -> bool {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    hkcu.open_subkey(r"Software\Microsoft\DirectX\UserGpuPreferences")
        .ok()
        .and_then(|k| k.get_value::<String, _>("DirectXUserGlobalSettings").ok())
        .map(|s| {
            s.split(';')
                .any(|tok| tok.trim().eq_ignore_ascii_case("SwapEffectUpgradeEnable=1"))
        })
        .unwrap_or(false)
}

#[cfg(target_os = "windows")]
fn read_mouse_accel_disabled() -> bool {
    let mut params = [0i32; 3];
    let res = unsafe {
        SystemParametersInfoW(
            SPI_GETMOUSE,
            0,
            Some(params.as_mut_ptr().cast()),
            Default::default(),
        )
    };
    res.is_ok() && params[2] == 0
}

#[cfg(target_os = "windows")]
fn set_mouse_accel_disabled(disable: bool) {
    let already_disabled = read_mouse_accel_disabled();
    if already_disabled == disable {
        return;
    }
    let mut params = if disable { [0i32, 0, 0] } else { [6i32, 10, 1] };
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_SETMOUSE,
            0,
            Some(params.as_mut_ptr().cast()),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        );
    }
}

/* -------------------------------------------------------------------------
   Process Priority, EcoQoS Containment, CPU Sets & Smart RAM Guard
   ------------------------------------------------------------------------- */

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn is_throttlable_background_app(proc_name: &str) -> bool {
    matches!(
        proc_name.trim().to_ascii_lowercase().as_str(),
        "chrome.exe"
            | "msedge.exe"
            | "firefox.exe"
            | "opera.exe"
            | "opera_gx.exe"
            | "brave.exe"
            | "spotify.exe"
            | "steamwebhelper.exe"
            | "epicwebhelper.exe"
            | "epicgameslauncher.exe"
            | "eadesktop.exe"
            | "ealauncher.exe"
            | "battle.net.exe"
            | "riotclientux.exe"
            | "riotclientuxrender.exe"
            | "teams.exe"
            | "ms-teams.exe"
            | "onedrive.exe"
            | "slack.exe"
            | "wallpaper32.exe"
            | "wallpaper64.exe"
            | "lively.exe"
            | "icue.exe"
            | "armourycrate.exe"
            | "lghub_agent.exe"
            | "nzxt cam.exe"
            | "adobe desktop service.exe"
            | "ccxprocess.exe"
            | "creative cloud.exe"
    )
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn is_protected_process(proc_name: &str) -> bool {
    matches!(
        proc_name.trim().to_ascii_lowercase().as_str(),
        "system"
            | "registry"
            | "smss.exe"
            | "csrss.exe"
            | "wininit.exe"
            | "services.exe"
            | "lsass.exe"
            | "dwm.exe"
            | "svchost.exe"
            | "explorer.exe"
            | "audiodg.exe"
            | "discord.exe"
            | "discordptb.exe"
            | "discordcanary.exe"
            | "obs64.exe"
            | "ffmpeg.exe"
            | "steam.exe"
            | "vgc.exe"
            | "vgtray.exe"
            | "easyanticheat_eos.exe"
            | "beservice.exe"
            | "game-launcher.exe"
            | "kuro.exe"
            | "steam-launcher.exe"
    )
}

#[cfg(target_os = "windows")]
fn set_pid_priority(pid: u32, priority: PROCESS_CREATION_FLAGS) -> bool {
    unsafe {
        let Ok(handle) = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_INFORMATION,
            false,
            pid,
        ) else {
            return false;
        };
        let ok = SetPriorityClass(handle, priority).is_ok();
        let _ = CloseHandle(handle);
        ok
    }
}

#[cfg(target_os = "windows")]
fn set_process_eco_qos(pid: u32, mode: EcoQosMode) -> bool {
    let (control_mask, state_mask) = match mode {
        EcoQosMode::Enable => (
            PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        ),
        EcoQosMode::Disable => (PROCESS_POWER_THROTTLING_EXECUTION_SPEED, 0),
        EcoQosMode::Default => (0, 0),
    };
    let state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: control_mask,
        StateMask: state_mask,
    };
    unsafe {
        let Ok(handle) = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_INFORMATION,
            false,
            pid,
        ) else {
            return false;
        };
        let ok = SetProcessInformation(
            handle,
            ProcessPowerThrottling,
            (&state as *const PROCESS_POWER_THROTTLING_STATE).cast(),
            std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        )
        .is_ok();
        let _ = CloseHandle(handle);
        ok
    }
}

#[cfg(target_os = "windows")]
fn set_process_cpu_sets(pid: u32, cpu_set_ids: Option<&[u32]>) -> bool {
    unsafe {
        let Ok(handle) = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_INFORMATION,
            false,
            pid,
        ) else {
            return false;
        };
        let ok = SetProcessDefaultCpuSets(handle, cpu_set_ids).as_bool();
        let _ = CloseHandle(handle);
        ok
    }
}

#[cfg(target_os = "windows")]
fn trim_background_ram_mb() -> u64 {
    let self_pid = std::process::id();
    let mut sys = sys_monitor_mutex().lock().unwrap_or_else(|e| e.into_inner());
    sys.refresh_memory();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing(),
    );
    let before_avail = sys.available_memory();

    for (pid, proc_info) in sys.processes() {
        let raw_pid = pid.as_u32();
        if raw_pid <= 4 || raw_pid == self_pid {
            continue;
        }
        let pname = proc_info.name().to_string_lossy().to_ascii_lowercase();
        if is_protected_process(&pname) {
            continue;
        }
        unsafe {
            if let Ok(handle) =
                OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA, false, raw_pid)
            {
                let _ = K32EmptyWorkingSet(handle);
                let _ = CloseHandle(handle);
            }
        }
    }

    sys.refresh_memory();
    let after_avail = sys.available_memory();
    after_avail.saturating_sub(before_avail) / (1024 * 1024)
}

#[cfg(target_os = "windows")]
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
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_cpu(),
    );

    for (pid, proc_info) in sys.processes() {
        let raw_pid = pid.as_u32();
        if raw_pid <= 4 || raw_pid == self_pid || game_pids.contains(&raw_pid) {
            continue;
        }
        let pname_orig = proc_info.name().to_string_lossy().to_string();
        let pname_lower = pname_orig.to_ascii_lowercase();
        if is_protected_process(&pname_lower) {
            continue;
        }

        let is_known_hog = is_throttlable_background_app(&pname_lower);
        let cpu_total_pct = proc_info.cpu_usage() / logical;
        let is_cpu_spike = settings.pro_balance_dynamic && cpu_total_pct >= cpu_threshold;

        if !((settings.throttle_background_apps && is_known_hog) || is_cpu_spike) {
            continue;
        }

        if is_cpu_spike && !is_known_hog {
            rt.pro_balance_caught.insert(raw_pid);
        }

        if !rt.throttled_pids.contains(&raw_pid)
            && set_pid_priority(raw_pid, BELOW_NORMAL_PRIORITY_CLASS)
        {
            rt.throttled_pids.insert(raw_pid);
            rt.contained_names.insert(pname_orig.clone());
        }

        if settings.eco_qos_background
            && !rt.eco_qos_pids.contains(&raw_pid)
            && set_process_eco_qos(raw_pid, EcoQosMode::Enable)
        {
            rt.eco_qos_pids.insert(raw_pid);
            rt.contained_names.insert(pname_orig.clone());
        }

        if settings.cpu_sets_optimization
            && !topology.bg_cpu_sets.is_empty()
            && !rt.cpu_set_pids.contains(&raw_pid)
            && set_process_cpu_sets(raw_pid, Some(&topology.bg_cpu_sets))
        {
            rt.cpu_set_pids.insert(raw_pid);
        }
    }
}

#[cfg(target_os = "windows")]
fn apply_game_mode_tweaks(enable_game_mode: bool, disable_dvr: bool) {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    if enable_game_mode {
        if let Ok((key, _)) = hkcu.create_subkey(r"Software\Microsoft\GameBar") {
            let _ = key.set_value("AutoGameModeEnabled", &1u32);
            let _ = key.set_value("AllowAutoGameMode", &1u32);
        }
    }
    if disable_dvr {
        if let Ok((key, _)) = hkcu.create_subkey(r"System\GameConfigStore") {
            let _ = key.set_value("GameDVR_Enabled", &0u32);
        }
        if let Ok((key, _)) =
            hkcu.create_subkey(r"Software\Microsoft\Windows\CurrentVersion\GameDVR")
        {
            let _ = key.set_value("AppCaptureEnabled", &0u32);
        }
    }
}

#[cfg(target_os = "windows")]
fn read_windows_gaming_flags() -> (bool, bool) {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let game_mode = hkcu
        .open_subkey(r"Software\Microsoft\GameBar")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("AutoGameModeEnabled").ok())
        .map(|v| v != 0)
        .unwrap_or(true);

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let hags = hklm
        .open_subkey(r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("HwSchMode").ok())
        .map(|v| v == 2)
        .unwrap_or(false);

    (game_mode, hags)
}

fn read_system_telemetry() -> (f32, f32, f32, f32) {
    let mut sys = sys_monitor_mutex().lock().unwrap_or_else(|e| e.into_inner());
    sys.refresh_cpu_usage();
    sys.refresh_memory();

    let total_gb = sys.total_memory() as f32 / (1024.0 * 1024.0 * 1024.0);
    let avail_gb = sys.available_memory() as f32 / (1024.0 * 1024.0 * 1024.0);
    let used_pct = if sys.total_memory() > 0 {
        ((sys.total_memory().saturating_sub(sys.available_memory())) as f32
            / sys.total_memory() as f32)
            * 100.0
    } else {
        0.0
    };
    let cpu_pct = sys.global_cpu_usage();
    (used_pct, avail_gb, total_gb, cpu_pct)
}

#[cfg(target_os = "windows")]
fn compute_optimization_score(
    game_mode: bool,
    hags: bool,
    direct_flip: bool,
    timer_ms: f32,
    power_name: &str,
    ram_available_gb: f32,
    ram_used_pct: f32,
    active_boost: bool,
) -> u32 {
    let mut score = 0u32;
    if game_mode {
        score += 15;
    }
    if hags {
        score += 15;
    }
    if direct_flip {
        score += 15;
    }
    if timer_ms <= 1.2 {
        score += 15;
    } else if active_boost {
        score += 8;
    }
    let power_l = power_name.to_ascii_lowercase();
    if power_l.contains("performances") || power_l.contains("performance") || power_l.contains("ultime") {
        score += 15;
    } else {
        score += 6;
    }
    if ram_available_gb >= 4.0 || ram_used_pct < 75.0 {
        score += 15;
    } else if ram_available_gb >= 2.0 {
        score += 8;
    }
    if active_boost {
        score += 10;
    }
    score.min(100)
}

#[cfg(target_os = "windows")]
fn build_status_snapshot(rt: &OptimizerRuntime) -> BoostStatus {
    let (ram_used_pct, ram_available_gb, ram_total_gb, cpu_usage_pct) = read_system_telemetry();
    let (_, power_plan_name) = get_active_power_scheme();
    let (game_mode_enabled, hags_enabled) = read_windows_gaming_flags();
    let timer_resolution_ms = query_timer_resolution_ms();
    let direct_flip_enabled = read_direct_flip_enabled();
    let mouse_accel_disabled = read_mouse_accel_disabled();
    let topology = detect_cpu_topology();
    let optimization_score = compute_optimization_score(
        game_mode_enabled,
        hags_enabled,
        direct_flip_enabled,
        timer_resolution_ms,
        &power_plan_name,
        ram_available_gb,
        ram_used_pct,
        rt.active,
    );

    BoostStatus {
        active: rt.active,
        boosted_game: rt.boosted_game.clone(),
        ram_freed_mb: rt.ram_freed_mb,
        ram_used_pct,
        ram_available_gb,
        ram_total_gb,
        cpu_usage_pct,
        power_plan_name,
        boosted_pids_count: rt.boosted_pids.len(),
        throttled_apps_count: rt.throttled_pids.len(),
        game_mode_enabled,
        hags_enabled,
        last_boost_summary: rt.last_boost_summary.clone(),
        optimization_score,
        timer_resolution_ms,
        timer_boost_active: rt.timer_boost_active,
        direct_flip_enabled,
        mouse_accel_disabled,
        eco_qos_apps_count: rt.eco_qos_pids.len(),
        pro_balance_caught_count: rt.pro_balance_caught.len(),
        cpu_topology: topology.summary.clone(),
        contained_apps: rt.contained_names.iter().take(8).cloned().collect(),
        realtime_loop_active: rt.realtime_loop_active,
        realtime_ticks: rt.realtime_ticks,
        foreground_boosted_app: rt.foreground_boosted_app.clone(),
    }
}

pub fn preset_to_settings(preset: &str) -> BoostSettings {
    match preset.trim().to_ascii_lowercase().as_str() {
        "balanced" => BoostSettings {
            profile: "balanced".to_string(),
            realtime_boost: false,
            auto_boost_on_launch: true,
            high_performance_power: false,
            high_cpu_priority: true,
            cpu_sets_optimization: true,
            eco_qos_background: true,
            pro_balance_dynamic: false,
            high_res_timer: false,
            directx_gpu_optimizations: true,
            trim_ram_on_launch: false,
            throttle_background_apps: true,
            enable_windows_game_mode: true,
            disable_game_dvr: false,
            disable_mouse_accel: false,
        },
        "extreme" => BoostSettings {
            profile: "extreme".to_string(),
            realtime_boost: true,
            auto_boost_on_launch: true,
            high_performance_power: true,
            high_cpu_priority: true,
            cpu_sets_optimization: true,
            eco_qos_background: true,
            pro_balance_dynamic: true,
            high_res_timer: true,
            directx_gpu_optimizations: true,
            trim_ram_on_launch: true,
            throttle_background_apps: true,
            enable_windows_game_mode: true,
            disable_game_dvr: true,
            disable_mouse_accel: false,
        },
        _ => BoostSettings {
            profile: "competitive".to_string(),
            ..BoostSettings::default()
        },
    }
}

pub fn resolve_effective_boost_settings(
    base: &BoostSettings,
    override_profile: Option<&str>,
) -> Option<BoostSettings> {
    let raw = override_profile.map(|s| s.trim().to_ascii_lowercase());
    match raw.as_deref() {
        Some("off") => None,
        Some("balanced") => Some(preset_to_settings("balanced")),
        Some("competitive") => Some(preset_to_settings("competitive")),
        Some("extreme") => Some(preset_to_settings("extreme")),
        _ => {
            if base.auto_boost_on_launch {
                Some(base.clone())
            } else {
                None
            }
        }
    }
}

#[cfg(target_os = "windows")]
pub fn get_boost_status() -> BoostStatus {
    let guard = runtime_mutex().lock().unwrap_or_else(|e| e.into_inner());
    build_status_snapshot(&guard)
}

#[cfg(target_os = "windows")]
pub fn apply_windows_baseline_tweaks(settings: &BoostSettings) -> BoostStatus {
    apply_game_mode_tweaks(settings.enable_windows_game_mode, settings.disable_game_dvr);
    if settings.directx_gpu_optimizations {
        apply_directx_global_directflip();
    }
    if settings.disable_mouse_accel {
        set_mouse_accel_disabled(true);
    }
    let mut guard = runtime_mutex().lock().unwrap_or_else(|e| e.into_inner());
    guard.last_boost_summary =
        "Configuration Windows Gaming & DirectFlip appliquée".to_string();
    build_status_snapshot(&guard)
}

#[cfg(target_os = "windows")]
pub fn activate_boost_for_launch(
    settings: &BoostSettings,
    game_name: &str,
    exe_path: Option<&str>,
) -> BoostStatus {
    if settings.enable_windows_game_mode || settings.disable_game_dvr {
        apply_game_mode_tweaks(settings.enable_windows_game_mode, settings.disable_game_dvr);
    }
    if settings.directx_gpu_optimizations {
        apply_directx_global_directflip();
        if let Some(exe) = exe_path {
            register_game_high_perf_gpu(exe);
        }
    }
    if settings.disable_mouse_accel {
        set_mouse_accel_disabled(true);
    }

    let mut freed = 0u64;
    if settings.trim_ram_on_launch {
        freed = trim_background_ram_mb();
    }

    let mut guard = runtime_mutex().lock().unwrap_or_else(|e| e.into_inner());
    if settings.high_performance_power {
        switch_to_high_performance_power(&mut guard.saved_power_guid);
    }
    if settings.high_res_timer {
        guard.timer_boost_active = enable_high_res_timer();
    }
    if freed > 0 {
        guard.ram_freed_mb = guard.ram_freed_mb.saturating_add(freed);
    }
    if settings.trim_ram_on_launch {
        guard.last_ram_trim_at = Some(Instant::now());
    }

    let empty_games = HashSet::new();
    apply_background_containment(&mut guard, settings, &empty_games);

    guard.active = true;
    guard.boosted_game = Some(game_name.to_string());
    guard.last_boost_summary = format!(
        "{game_name} · Timer {:.2}ms · +{freed} Mo RAM · {} app(s) contenues",
        query_timer_resolution_ms(),
        guard.throttled_pids.len().max(guard.eco_qos_pids.len())
    );

    build_status_snapshot(&guard)
}

#[cfg(target_os = "windows")]
pub fn maintain_boost_for_running_game(
    settings: &BoostSettings,
    game_name: &str,
    game_pids: &[u32],
    exe_path: Option<&str>,
) {
    let mut guard = runtime_mutex().lock().unwrap_or_else(|e| e.into_inner());
    let first_activation = !guard.active;

    if first_activation {
        if settings.enable_windows_game_mode || settings.disable_game_dvr {
            apply_game_mode_tweaks(settings.enable_windows_game_mode, settings.disable_game_dvr);
        }
        if settings.directx_gpu_optimizations {
            apply_directx_global_directflip();
            if let Some(exe) = exe_path {
                register_game_high_perf_gpu(exe);
            }
        }
        if settings.disable_mouse_accel {
            set_mouse_accel_disabled(true);
        }
        if settings.high_performance_power {
            switch_to_high_performance_power(&mut guard.saved_power_guid);
        }
        if settings.high_res_timer {
            guard.timer_boost_active = enable_high_res_timer();
        }
    }

    // Smart RAM Guard: trim once on first activation or if free RAM drops below 2048 MB (60s cooldown)
    if settings.trim_ram_on_launch {
        let should_trim = if first_activation && guard.last_ram_trim_at.is_none() {
            true
        } else {
            let cooldown_ok = guard
                .last_ram_trim_at
                .map(|t| t.elapsed() >= Duration::from_secs(60))
                .unwrap_or(true);
            let avail_mb = {
                let mut sys = sys_monitor_mutex().lock().unwrap_or_else(|e| e.into_inner());
                sys.refresh_memory();
                sys.available_memory() / (1024 * 1024)
            };
            cooldown_ok && avail_mb < 2048
        };
        if should_trim {
            let freed = trim_background_ram_mb();
            guard.ram_freed_mb = guard.ram_freed_mb.saturating_add(freed);
            guard.last_ram_trim_at = Some(Instant::now());
        }
    }

    let game_pid_set: HashSet<u32> = game_pids.iter().copied().collect();
    let topology = detect_cpu_topology();

    for &pid in game_pids {
        if settings.high_cpu_priority && !guard.boosted_pids.contains(&pid) {
            if set_pid_priority(pid, HIGH_PRIORITY_CLASS) {
                guard.boosted_pids.insert(pid);
            }
        }
        if settings.eco_qos_background {
            // Explicitly shield game process from Windows 11 Efficiency Mode throttling
            let _ = set_process_eco_qos(pid, EcoQosMode::Disable);
        }
        if settings.cpu_sets_optimization
            && !topology.game_cpu_sets.is_empty()
            && !guard.cpu_set_pids.contains(&pid)
            && set_process_cpu_sets(pid, Some(&topology.game_cpu_sets))
        {
            guard.cpu_set_pids.insert(pid);
        }
    }

    apply_background_containment(&mut guard, settings, &game_pid_set);

    guard.active = true;
    guard.boosted_game = Some(game_name.to_string());
    if first_activation || guard.last_boost_summary.is_empty() {
        guard.last_boost_summary = format!(
            "{game_name} · Timer {:.2}ms · {} processus Haute · {} app(s) contenues",
            query_timer_resolution_ms(),
            guard.boosted_pids.len(),
            guard.throttled_pids.len().max(guard.eco_qos_pids.len())
        );
    }
}

#[cfg(target_os = "windows")]
pub fn restore_after_game() -> BoostStatus {
    let mut guard = runtime_mutex().lock().unwrap_or_else(|e| e.into_inner());
    let had_active = guard.active
        || guard.saved_power_guid.is_some()
        || guard.timer_boost_active
        || !guard.throttled_pids.is_empty()
        || !guard.eco_qos_pids.is_empty()
        || !guard.cpu_set_pids.is_empty()
        || !guard.boosted_pids.is_empty();

    if let Some(prev_guid) = guard.saved_power_guid.take() {
        let _ = set_power_scheme(&prev_guid);
    }
    if guard.timer_boost_active {
        release_high_res_timer();
        guard.timer_boost_active = false;
    }

    let pids_priority: Vec<u32> = guard.throttled_pids.drain().collect();
    for pid in pids_priority {
        let _ = set_pid_priority(pid, NORMAL_PRIORITY_CLASS);
    }

    let pids_eco: Vec<u32> = guard.eco_qos_pids.drain().collect();
    for pid in pids_eco {
        let _ = set_process_eco_qos(pid, EcoQosMode::Default);
    }

    let pids_cpuset: Vec<u32> = guard.cpu_set_pids.drain().collect();
    for pid in pids_cpuset {
        let _ = set_process_cpu_sets(pid, None);
    }

    guard.boosted_pids.clear();
    guard.pro_balance_caught.clear();
    guard.contained_names.clear();
    guard.active = false;
    guard.boosted_game = None;
    guard.foreground_boosted_app = None;
    guard.realtime_loop_active = false;
    guard.realtime_baseline_applied = false;
    guard.ram_freed_mb = 0;
    guard.last_ram_trim_at = None;

    if had_active {
        guard.last_boost_summary =
            "Système restauré à l'état normal après fermeture".to_string();
    }

    build_status_snapshot(&guard)
}

/* -------------------------------------------------------------------------
   Real-Time Continuous Max Boost Daemon (1.5s tick)
   ------------------------------------------------------------------------- */

#[cfg(target_os = "windows")]
fn detect_foreground_pid_and_info() -> Option<(u32, String, Option<String>)> {
    let fg_pid = unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return None;
        }
        let mut pid = 0u32;
        let _ = GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid <= 4 || pid == std::process::id() {
            return None;
        }
        pid
    };

    let mut sys = sys_monitor_mutex().lock().unwrap_or_else(|e| e.into_inner());
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[Pid::from_u32(fg_pid)]),
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
    );
    let proc_info = sys.process(Pid::from_u32(fg_pid))?;
    let name = proc_info.name().to_string_lossy().to_string();
    let exe = proc_info.exe().map(|p| p.to_string_lossy().to_string());
    Some((fg_pid, name, exe))
}

#[cfg(target_os = "windows")]
fn realtime_boost_tick(settings: &BoostSettings) {
    let fg_info = detect_foreground_pid_and_info();
    let fg_eligible = fg_info.as_ref().and_then(|(pid, name, exe)| {
        let lower = name.to_ascii_lowercase();
        if is_protected_process(&lower) || is_throttlable_background_app(&lower) {
            None
        } else {
            Some((*pid, name.clone(), exe.clone()))
        }
    });

    if let Some((_, _, Some(ref exe))) = fg_eligible {
        if settings.directx_gpu_optimizations {
            register_game_high_perf_gpu(exe);
        }
    }

    let mut guard = runtime_mutex().lock().unwrap_or_else(|e| e.into_inner());
    if !guard.realtime_baseline_applied {
        if settings.enable_windows_game_mode || settings.disable_game_dvr {
            apply_game_mode_tweaks(settings.enable_windows_game_mode, settings.disable_game_dvr);
        }
        if settings.directx_gpu_optimizations {
            apply_directx_global_directflip();
        }
        if settings.disable_mouse_accel {
            set_mouse_accel_disabled(true);
        }
        if settings.high_performance_power {
            switch_to_high_performance_power(&mut guard.saved_power_guid);
        }
        if settings.high_res_timer {
            guard.timer_boost_active = enable_high_res_timer();
        }
        guard.realtime_baseline_applied = true;
    }

    guard.realtime_loop_active = true;
    guard.active = true;
    guard.realtime_ticks = guard.realtime_ticks.saturating_add(1);

    let mut active_protected_pids: HashSet<u32> = guard.boosted_pids.iter().copied().collect();
    if let Some((fg_pid, ref fg_name, _)) = fg_eligible {
        active_protected_pids.insert(fg_pid);
        guard.foreground_boosted_app = Some(fg_name.clone());

        if settings.high_cpu_priority && !guard.boosted_pids.contains(&fg_pid) {
            if set_pid_priority(fg_pid, HIGH_PRIORITY_CLASS) {
                guard.boosted_pids.insert(fg_pid);
            }
        }
        if settings.eco_qos_background {
            let _ = set_process_eco_qos(fg_pid, EcoQosMode::Disable);
        }
        let topology = detect_cpu_topology();
        if settings.cpu_sets_optimization
            && !topology.game_cpu_sets.is_empty()
            && !guard.cpu_set_pids.contains(&fg_pid)
            && set_process_cpu_sets(fg_pid, Some(&topology.game_cpu_sets))
        {
            guard.cpu_set_pids.insert(fg_pid);
        }
    } else {
        guard.foreground_boosted_app = None;
    }

    apply_background_containment(&mut guard, settings, &active_protected_pids);

    if settings.trim_ram_on_launch {
        let should_trim = if guard.last_ram_trim_at.is_none() {
            true
        } else {
            let cooldown_ok = guard
                .last_ram_trim_at
                .map(|t| t.elapsed() >= Duration::from_secs(30))
                .unwrap_or(true);
            if !cooldown_ok {
                false
            } else {
                let mut sys = sys_monitor_mutex().lock().unwrap_or_else(|e| e.into_inner());
                sys.refresh_memory();
                let total = sys.total_memory().max(1);
                let avail = sys.available_memory();
                let avail_mb = avail / (1024 * 1024);
                let used_pct = ((total.saturating_sub(avail)) as f32 / total as f32) * 100.0;
                avail_mb < 2560 || used_pct > 82.0
            }
        };

        if should_trim {
            drop(guard);
            let freed = trim_background_ram_mb();
            let mut g2 = runtime_mutex().lock().unwrap_or_else(|e| e.into_inner());
            g2.ram_freed_mb = g2.ram_freed_mb.saturating_add(freed);
            g2.last_ram_trim_at = Some(Instant::now());
            return;
        }
    }

    if guard.realtime_ticks % 2 == 1 {
        let label = guard
            .boosted_game
            .as_deref()
            .or(guard.foreground_boosted_app.as_deref())
            .unwrap_or("Système");
        guard.last_boost_summary = format!(
            "Temps réel #{0} · Focus: {label} · Timer {1:.2}ms · {2} app(s) contenues",
            guard.realtime_ticks,
            query_timer_resolution_ms(),
            guard.throttled_pids.len().max(guard.eco_qos_pids.len())
        );
    }
}

#[cfg(target_os = "windows")]
pub fn start_realtime_boost_daemon(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        loop {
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
        }
    });
}

/* -------------------------------------------------------------------------
   Multi-Vendor Shader & Temp Cache Cleaner
   ------------------------------------------------------------------------- */

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn clean_old_files_in_dir(dir: &Path, min_age: Duration, depth: u8) -> (u64, u64) {
    if depth > 2 {
        return (0, 0);
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return (0, 0);
    };
    let mut files_removed = 0u64;
    let mut bytes_freed = 0u64;

    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.is_dir() {
            let (f, b) = clean_old_files_in_dir(&path, min_age, depth + 1);
            files_removed = files_removed.saturating_add(f);
            bytes_freed = bytes_freed.saturating_add(b);
            let _ = fs::remove_dir(&path);
        } else if meta.is_file() {
            let old_enough = meta
                .modified()
                .ok()
                .and_then(|m| m.elapsed().ok())
                .map(|age| age >= min_age)
                .unwrap_or(false);
            if !old_enough {
                continue;
            }
            let size = meta.len();
            if fs::remove_file(&path).is_ok() {
                files_removed = files_removed.saturating_add(1);
                bytes_freed = bytes_freed.saturating_add(size);
            }
        }
    }
    (files_removed, bytes_freed)
}

#[cfg(target_os = "windows")]
pub fn clean_shader_and_temp_cache() -> CacheCleanResult {
    let min_age = Duration::from_secs(30 * 60);
    let mut total_files = 0u64;
    let mut total_bytes = 0u64;
    let mut sources_cleaned = Vec::new();

    let mut targets: Vec<(&'static str, PathBuf)> = vec![("Windows Temp", std::env::temp_dir())];
    if let Ok(local_app) = std::env::var("LOCALAPPDATA") {
        let base = PathBuf::from(local_app);
        targets.push(("DirectX Cache", base.join("D3DSCache")));
        targets.push(("NVIDIA DXCache", base.join(r"NVIDIA\DXCache")));
        targets.push(("NVIDIA GLCache", base.join(r"NVIDIA\GLCache")));
        targets.push(("AMD DxCache", base.join(r"AMD\DxCache")));
        targets.push(("AMD GLCache", base.join(r"AMD\GLCache")));
        targets.push(("Intel ShaderCache", base.join(r"Intel\ShaderCache")));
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

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::*;

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
pub fn get_boost_status() -> BoostStatus {
    let (ram_used_pct, ram_available_gb, ram_total_gb, cpu_usage_pct) = read_system_telemetry();
    let topology = detect_cpu_topology();
    BoostStatus {
        active: false,
        boosted_game: None,
        ram_freed_mb: 0,
        ram_used_pct,
        ram_available_gb,
        ram_total_gb,
        cpu_usage_pct,
        power_plan_name: "Standard".to_string(),
        boosted_pids_count: 0,
        throttled_apps_count: 0,
        game_mode_enabled: false,
        hags_enabled: false,
        last_boost_summary: "Game Launcher Boost (Windows uniquement)".to_string(),
        optimization_score: 0,
        timer_resolution_ms: 1.0,
        timer_boost_active: false,
        direct_flip_enabled: false,
        mouse_accel_disabled: false,
        eco_qos_apps_count: 0,
        pro_balance_caught_count: 0,
        cpu_topology: topology.summary.clone(),
        contained_apps: Vec::new(),
        realtime_loop_active: false,
        realtime_ticks: 0,
        foreground_boosted_app: None,
    }
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
pub fn apply_windows_baseline_tweaks(_settings: &BoostSettings) -> BoostStatus {
    get_boost_status()
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
pub fn activate_boost_for_launch(
    _settings: &BoostSettings,
    _game_name: &str,
    _exe_path: Option<&str>,
) -> BoostStatus {
    get_boost_status()
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
pub fn maintain_boost_for_running_game(
    _settings: &BoostSettings,
    _game_name: &str,
    _game_pids: &[u32],
    _exe_path: Option<&str>,
) {
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
pub fn restore_after_game() -> BoostStatus {
    get_boost_status()
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
pub fn start_realtime_boost_daemon(_app: tauri::AppHandle) {}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
pub fn clean_shader_and_temp_cache() -> CacheCleanResult {
    CacheCleanResult {
        files_removed: 0,
        freed_mb: 0.0,
        sources_cleaned: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_powercfg_guid_and_name() {
        let sample = "Mode de gestion de l'alimentation actif : 381b4222-f694-41f0-9685-ff5bb260df2e  (Utilisation normale)";
        let (guid, name) = parse_powercfg_active_scheme(sample).expect("parsed");
        assert_eq!(guid, "381b4222-f694-41f0-9685-ff5bb260df2e");
        assert_eq!(name, "Utilisation normale");
    }

    #[test]
    fn test_is_throttlable_background_app() {
        assert!(is_throttlable_background_app("chrome.exe"));
        assert!(is_throttlable_background_app("Spotify.exe"));
        assert!(!is_throttlable_background_app("overwatch.exe"));
        assert!(!is_throttlable_background_app("VALORANT-Win64-Shipping.exe"));
    }

    #[test]
    fn test_merge_directflip_registry_value() {
        let merged = merge_directx_user_pref("VRROptimizeEnable=1;", "SwapEffectUpgradeEnable", "1");
        assert!(merged.contains("VRROptimizeEnable=1"));
        assert!(merged.contains("SwapEffectUpgradeEnable=1"));
        let updated = merge_directx_user_pref(
            "SwapEffectUpgradeEnable=0;VRROptimizeEnable=1;",
            "SwapEffectUpgradeEnable",
            "1",
        );
        assert!(!updated.contains("SwapEffectUpgradeEnable=0"));
        assert!(updated.contains("SwapEffectUpgradeEnable=1"));
    }

    #[test]
    fn test_classify_cpu_topology_hybrid_and_ccd() {
        let hybrid = vec![
            RawCpuSetEntry { id: 256, core_index: 0, l3_index: 0, eff_class: 1 },
            RawCpuSetEntry { id: 257, core_index: 0, l3_index: 0, eff_class: 1 },
            RawCpuSetEntry { id: 258, core_index: 2, l3_index: 1, eff_class: 0 },
        ];
        let res_h = classify_cpu_topology(&hybrid);
        assert_eq!(res_h.summary.architecture_kind, "hybrid");
        assert_eq!(res_h.game_cpu_sets, vec![256, 257]);
        assert_eq!(res_h.bg_cpu_sets, vec![258]);

        let ccd = vec![
            RawCpuSetEntry { id: 1, core_index: 0, l3_index: 0, eff_class: 0 },
            RawCpuSetEntry { id: 2, core_index: 8, l3_index: 1, eff_class: 0 },
        ];
        let res_c = classify_cpu_topology(&ccd);
        assert_eq!(res_c.summary.architecture_kind, "multi_ccd");
        assert_eq!(res_c.game_cpu_sets, vec![1]);
        assert_eq!(res_c.bg_cpu_sets, vec![2]);
    }

    #[test]
    fn test_resolve_effective_boost_profile() {
        let base = BoostSettings::default();
        assert!(resolve_effective_boost_settings(&base, Some("off")).is_none());
        let bal = resolve_effective_boost_settings(&base, Some("balanced")).expect("balanced");
        assert!(!bal.high_res_timer);
        assert!(!bal.realtime_boost);
        assert!(bal.directx_gpu_optimizations);
        let ext = resolve_effective_boost_settings(&base, Some("extreme")).expect("extreme");
        assert!(ext.disable_game_dvr);
        assert!(ext.high_res_timer);
        assert!(ext.realtime_boost);
    }

    #[test]
    fn test_realtime_boost_default_and_presets() {
        let def = BoostSettings::default();
        assert!(def.realtime_boost);
        let comp = preset_to_settings("competitive");
        assert!(comp.realtime_boost);
        assert!(comp.pro_balance_dynamic);
    }
}
