use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
#[cfg(target_os = "windows")]
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
#[cfg(not(target_os = "windows"))]
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use tauri::{AppHandle, Emitter};
#[cfg(target_os = "windows")]
use windows::Win32::Foundation::HWND;
#[cfg(target_os = "windows")]
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

use crate::capture::{
    buffer_dir, get_replay_status, record_engine_event, save_replay_clip_with_meta,
    set_active_game_telemetry, start_replay_buffer, stop_replay_buffer_process,
};
use crate::commands::{collect_running_games_and_pids, get_games, today_ymd};
use crate::launchers_local::is_external_launcher_id;
use crate::models::{Game, PlaySession};
use crate::ocr;
use crate::optimizer;
use crate::overlay;
use crate::steam_local::{detect_active_steam_account, detect_steam_path, scan_steam_games};
use crate::storage::{load_settings, save_settings_to_disk};

const KNOWN_EXTERNAL_GAMES: &[(&str, &str)] = &[
    ("valorant-win64-shipping.exe", "Valorant"),
    ("overwatch.exe", "Overwatch 2"),
    ("r5apex.exe", "Apex Legends"),
    ("r5apex_dx12.exe", "Apex Legends"),
    ("league of legends.exe", "League of Legends"),
    ("fortniteclient-win64-shipping.exe", "Fortnite"),
    ("rainbowsix.exe", "Rainbow Six Siege"),
    ("rainbowsix_vulkan.exe", "Rainbow Six Siege"),
    ("rocketleague.exe", "Rocket League"),
    ("cod.exe", "Call of Duty"),
    ("cs2.exe", "Counter-Strike 2"),
    ("dota2.exe", "Dota 2"),
    ("minecraft.windows.exe", "Minecraft"),
    ("tslgame.exe", "PUBG: Battlegrounds"),
    ("rustclient.exe", "Rust"),
    ("project8.exe", "Deadlock"),
    ("escapefromtarkov.exe", "Escape from Tarkov"),
    ("eldenring.exe", "Elden Ring"),
    ("helldivers2.exe", "Helldivers 2"),
    ("marvel-win64-shipping.exe", "Marvel Rivals"),
];

#[derive(Clone, Serialize)]
struct NoticePayload {
    message: String,
    kind: String,
    play_sound: bool,
}

type CooldownGuard = Arc<Mutex<Option<Instant>>>;

// Stable, installation-independent device label used to group sessions across restarts.
// A machine/user rename intentionally creates a new device identity.
pub(crate) fn remote_art_url(value: &str) -> String {
    let clean = value.trim();
    if clean.starts_with("https://") || clean.starts_with("http://") {
        clean.to_string()
    } else {
        String::new()
    }
}

pub(crate) fn local_device_identity(configured_name: &str) -> (String, String) {
    let detected_name = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "Game Launcher PC".to_string());
    let identity_name = detected_name.clone();
    let name = if configured_name.trim().is_empty() {
        detected_name
    } else {
        configured_name.trim().to_string()
    };
    let user = std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_default();
    let device_id = stable_identity_hash(&[
        &identity_name.to_ascii_lowercase(),
        &user.to_ascii_lowercase(),
    ]);
    (device_id, name)
}

// FNV-1a keeps device/session identifiers deterministic across app restarts and Rust upgrades.
fn stable_identity_hash(parts: &[&str]) -> String {
    let mut hash = 0xcbf29ce484222325u64;
    for part in parts {
        for byte in part.as_bytes() {
            hash ^= *byte as u64;
            hash = hash.wrapping_mul(0x100000001b3);
        }
        hash ^= 0xff;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

pub(crate) fn local_session_identity(device_id: &str, game_id: &str, started_at: u64) -> String {
    // The prefix distinguishes genuine Game Launcher watcher sessions from legacy
    // sessions previously reconstructed from Steam process logs.
    format!("gl_{}", stable_identity_hash(&[device_id, game_id, &started_at.to_string()]))
}

struct OcrJob {
    ts_path: PathBuf,
    ocr_tmp_dir: PathBuf,
    game_name: String,
    cooldown_secs: u64,
    /// When the segment was last written (≈ when its events happened).
    segment_time: SystemTime,
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
fn normalize_win_path(p: &str) -> String {
    p.replace('/', "\\").trim().to_ascii_lowercase()
}

#[cfg(target_os = "windows")]
#[repr(C)]
struct WinLocalTime {
    year: u16,
    month: u16,
    day_of_week: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    milliseconds: u16,
}

#[cfg(target_os = "windows")]
extern "system" {
    fn GetLocalTime(lp_system_time: *mut WinLocalTime);
}

#[cfg(target_os = "windows")]
fn current_local_date_time() -> (String, String) {
    let mut st = WinLocalTime {
        year: 0,
        month: 0,
        day_of_week: 0,
        day: 0,
        hour: 0,
        minute: 0,
        second: 0,
        milliseconds: 0,
    };
    unsafe {
        GetLocalTime(&mut st);
    }
    (
        format!("{:04}-{:02}-{:02}", st.year, st.month, st.day),
        format!("{:02}:{:02}", st.hour, st.minute),
    )
}

#[cfg(not(target_os = "windows"))]
fn current_local_date_time() -> (String, String) {
    if let Ok(out) = std::process::Command::new("date").arg("+%Y-%m-%d %H:%M").output() {
        let s = String::from_utf8_lossy(&out.stdout);
        if let Some((d, t)) = s.trim().split_once(' ') {
            return (d.to_string(), t.to_string());
        }
    }
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mins = (secs / 60) % 60;
    let hours = (secs / 3600) % 24;
    (crate::commands::today_ymd(), format!("{hours:02}:{mins:02}"))
}

fn try_claim_cooldown(guard: &CooldownGuard, cooldown_secs: u64) -> bool {
    let mut lock = guard.lock().unwrap_or_else(|e| e.into_inner());
    let allowed = lock
        .map(|last| last.elapsed() >= Duration::from_secs(cooldown_secs))
        .unwrap_or(true);
    if allowed {
        *lock = Some(Instant::now());
    }
    allowed
}

pub fn detect_active_external_game() -> Option<String> {
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
    );

    for proc_info in sys.processes().values() {
        let pname = proc_info.name().to_string_lossy().to_ascii_lowercase();
        for (exe_name, friendly) in KNOWN_EXTERNAL_GAMES {
            if pname == *exe_name {
                return Some((*friendly).to_string());
            }
        }
    }
    None
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
fn is_game_in_foreground(_games: &[Game], _custom_exes: &[String]) -> bool {
    true
}

/// X11/XWayland foreground check through xdotool/xprop. Matches the focused process (or its
/// Wine/Proton cmdline) against known games and tracked install dirs; permissive when the
/// session exposes no way to query the focused window (pure Wayland without XWayland focus).
#[cfg(target_os = "linux")]
fn is_game_in_foreground(games: &[Game], custom_exes: &[String]) -> bool {
    fn query(bin: &str, args: &[&str]) -> Option<String> {
        let out = std::process::Command::new(bin)
            .args(args)
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
            .ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
    }

    let fg_pid: u32 = match query("xdotool", &["getactivewindow", "getwindowpid"])
        .and_then(|s| s.parse().ok())
        .or_else(|| {
            let root = query("xprop", &["-root", "_NET_ACTIVE_WINDOW"])?;
            let wid = root.split_whitespace().last()?.to_string();
            let prop = query("xprop", &["-id", &wid, "_NET_WM_PID"])?;
            prop.split('=').nth(1)?.trim().parse().ok()
        }) {
        Some(p) => p,
        None => return true,
    };

    let comm = fs::read_to_string(format!("/proc/{fg_pid}/comm"))
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    let cmdline = fs::read(format!("/proc/{fg_pid}/cmdline"))
        .map(|b| String::from_utf8_lossy(&b).replace('\0', " ").replace('\\', "/").to_ascii_lowercase())
        .unwrap_or_default();
    let exe = fs::read_link(format!("/proc/{fg_pid}/exe"))
        .map(|p| p.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let haystack = format!("{exe} {cmdline}");

    if !comm.is_empty()
        && KNOWN_EXTERNAL_GAMES
            .iter()
            .any(|(name, _)| name.starts_with(&comm) && comm.len() >= 8 || *name == comm)
    {
        return true;
    }
    if KNOWN_EXTERNAL_GAMES.iter().any(|(name, _)| haystack.contains(name)) {
        return true;
    }

    for g in games {
        if let Some(dir) = &g.install_dir {
            let d = dir.replace('\\', "/").to_ascii_lowercase();
            if !d.is_empty() && haystack.contains(d.trim_end_matches('/')) {
                return true;
            }
        }
        if let Some(gexe) = &g.exe_path {
            let e = gexe.replace('\\', "/").to_ascii_lowercase();
            if !e.is_empty() && haystack.contains(&e) {
                return true;
            }
        }
    }
    for cexe in custom_exes {
        let e = cexe.replace('\\', "/").to_ascii_lowercase();
        if !e.is_empty() && haystack.contains(&e) {
            return true;
        }
    }
    false
}

/// Checks via Win32 GetForegroundWindow whether any tracked/known game window
/// is actively focused on screen so desktop menus/videos never trigger OCR clips.
#[cfg(target_os = "windows")]
fn is_game_in_foreground(games: &[Game], custom_exes: &[String]) -> bool {
    let fg_pid: u32 = unsafe {
        let hwnd: HWND = GetForegroundWindow();
        if hwnd.0.is_null() {
            return false;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        pid
    };
    if fg_pid == 0 {
        return false;
    }

    let pid = Pid::from_u32(fg_pid);
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
    );

    let Some(proc_info) = sys.process(pid) else {
        return false;
    };
    let pname = proc_info.name().to_string_lossy().to_ascii_lowercase();
    if KNOWN_EXTERNAL_GAMES.iter().any(|(exe, _)| *exe == pname) {
        return true;
    }

    let Some(exe_path) = proc_info.exe() else {
        return false;
    };
    let proc_path = normalize_win_path(&exe_path.to_string_lossy());

    for g in games {
        if let Some(dir) = &g.install_dir {
            let prefix = format!("{}\\", normalize_win_path(dir).trim_end_matches('\\'));
            if proc_path.starts_with(&prefix) {
                return true;
            }
        }
        if let Some(gexe) = &g.exe_path {
            if proc_path == normalize_win_path(gexe) {
                return true;
            }
        }
    }

    for cexe in custom_exes {
        if proc_path == normalize_win_path(cexe) {
            return true;
        }
    }
    false
}

/// Properly parses HTTP/1.1 headers + Content-Length across multiple TCP reads.
pub fn read_http_post_body<R: Read>(stream: &mut R) -> Option<String> {
    const MAX_HTTP_BYTES: usize = 262_144;
    let mut data: Vec<u8> = Vec::with_capacity(4096);
    let mut chunk = [0u8; 4096];
    let mut header_end: Option<usize> = None;
    let mut content_length: usize = 0;

    loop {
        if let Some(end) = header_end {
            if data.len() >= end + content_length {
                break;
            }
        }
        if data.len() >= MAX_HTTP_BYTES {
            break;
        }
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                data.extend_from_slice(&chunk[..n]);
                if header_end.is_none() {
                    if let Some(pos) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                        let end = pos + 4;
                        header_end = Some(end);
                        let headers = String::from_utf8_lossy(&data[..pos]);
                        for line in headers.lines() {
                            if let Some((k, v)) = line.split_once(':') {
                                if k.trim().eq_ignore_ascii_case("content-length") {
                                    content_length = v.trim().parse::<usize>().unwrap_or(0);
                                }
                            }
                        }
                    }
                }
            }
            Err(_) => break,
        }
    }

    let start = header_end?;
    let body_bytes = if content_length > 0 && data.len() >= start + content_length {
        &data[start..start + content_length]
    } else {
        &data[start..]
    };
    let body = String::from_utf8_lossy(body_bytes).trim().to_string();
    if body.is_empty() {
        None
    } else {
        Some(body)
    }
}

fn emit_auto_clip(
    app: &AppHandle,
    game_name: String,
    trigger_label: String,
    delay_ms: u64,
    until: Option<SystemTime>,
) {
    let app_clone = app.clone();
    std::thread::spawn(move || {
        if delay_ms > 0 {
            std::thread::sleep(Duration::from_millis(delay_ms));
        }
        let settings = load_settings(&app_clone);
        if !settings.capture.enabled {
            return;
        }
        let sound = settings.capture.sound_feedback;
        match save_replay_clip_with_meta(
            &app_clone,
            Some(game_name.clone()),
            true,
            Some(trigger_label.clone()),
            until,
        ) {
            Ok(item) => {
                overlay::show_overlay_notification(
                    &app_clone,
                    "autoclip",
                    format!("Auto-Clip · {trigger_label}"),
                    game_name.clone(),
                );
                let _ = app_clone.emit("capture-created", item);
                let _ = app_clone.emit(
                    "capture-notice",
                    NoticePayload {
                        message: format!("Auto-Clip ({trigger_label}) · {game_name}"),
                        kind: "clip".to_string(),
                        play_sound: sound,
                    },
                );
            }
            Err(err) => {
                record_engine_event(format!("Auto-clip ignoré : {err}"));
            }
        }
    });
}

/// An auto-clip waiting for the action to settle.
struct PendingAutoClip {
    game: String,
    label: String,
    priority: u32,
    /// Saved only if `priority` reaches this (e.g. a lone kill waits for a second one).
    min_priority: u32,
    first_at: Instant,
    due_at: Instant,
    /// Wall-clock time of the detected moment, used to close clips after their post-roll.
    clip_end: SystemTime,
}

static PENDING_AUTO_CLIP: Mutex<Option<PendingAutoClip>> = Mutex::new(None);

/// Longest a chain of events may push the save back, so the first event of
/// the chain is still inside the replay window.
const AUTO_CLIP_MAX_CHAIN: Duration = Duration::from_secs(10);

/// Medal-style auto-clip: an event opens a short window, events landing in it
/// extend it and upgrade the label (Double → Triple → Quad Kill), and a single
/// clip named after the best moment is saved once the action has settled.
/// `post_roll` is how long to keep recording after this event.
#[allow(clippy::too_many_arguments)]
fn request_auto_clip(
    app: &AppHandle,
    cooldown_guard: &CooldownGuard,
    cooldown_secs: u64,
    game: String,
    label: String,
    priority: u32,
    min_priority: u32,
    post_roll: Duration,
) {
    let now = Instant::now();
    let mut slot = PENDING_AUTO_CLIP.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(p) = slot.as_mut() {
        if p.game == game {
            extend_pending_clip(p, now, label, priority, min_priority, post_roll);
            return;
        }
    }
    // A previous game's pending clip must not consume this game's events.
    *slot = None;
    *slot = Some(PendingAutoClip {
        game,
        label,
        priority,
        min_priority,
        first_at: now,
        due_at: now + post_roll,
        clip_end: SystemTime::now() + post_roll,
    });
    drop(slot);

    let app = app.clone();
    let cooldown_guard = Arc::clone(cooldown_guard);
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(250));
        let mut slot = PENDING_AUTO_CLIP.lock().unwrap_or_else(|e| e.into_inner());
        if slot.as_ref().is_some_and(|p| Instant::now() < p.due_at) {
            continue;
        }
        let Some(p) = slot.take() else { return };
        drop(slot);
        if p.priority >= p.min_priority
            && get_replay_status(&app).active
            && try_claim_cooldown(&cooldown_guard, cooldown_secs)
        {
            emit_auto_clip(&app, p.game, p.label, 0, Some(p.clip_end));
        }
        return;
    });
}

/// Folds a new event into the pending clip: later save (capped by
/// AUTO_CLIP_MAX_CHAIN after the first event) and the best label wins.
fn extend_pending_clip(
    p: &mut PendingAutoClip,
    now: Instant,
    label: String,
    priority: u32,
    min_priority: u32,
    post_roll: Duration,
) {
    p.due_at = p.due_at.max((now + post_roll).min(p.first_at + AUTO_CLIP_MAX_CHAIN));
    p.clip_end = p.clip_end.max(SystemTime::now() + post_roll);
    if priority >= p.priority {
        p.priority = priority;
        p.label = label;
    }
    p.min_priority = p.min_priority.min(min_priority);
}

fn kill_chain_label(kills: u64) -> String {
    match kills {
        0 | 1 => "Kill".to_string(),
        2 => "Double Kill".to_string(),
        3 => "Triple Kill".to_string(),
        4 => "Quad Kill".to_string(),
        5 => "ACE".to_string(),
        k => format!("{k} Kills"),
    }
}

fn start_cs2_gsi_listener(app: AppHandle, cooldown_guard: CooldownGuard) {
    std::thread::spawn(move || {
        let Ok(listener) = TcpListener::bind("127.0.0.1:47892") else {
            return;
        };

        let mut last_round_kills: u64 = 0;
        let mut last_round_num: u64 = 0;

        for stream in listener.incoming().flatten() {
            let mut stream = stream;
            let _ = stream.set_read_timeout(Some(Duration::from_millis(1200)));

            let body_opt = read_http_post_body(&mut stream);
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n");

            let Some(body) = body_opt else {
                continue;
            };

            let settings = load_settings(&app);
            if !settings.capture.enabled || !settings.capture.auto_clip_cs2_gsi {
                continue;
            }

            let Ok(json) = serde_json::from_str::<serde_json::Value>(&body) else {
                continue;
            };

            // Only clip the local player, NEVER when spectating teammates while dead!
            let provider_id = json
                .get("provider")
                .and_then(|p| p.get("steamid"))
                .and_then(|s| s.as_str());
            let player_id = json
                .get("player")
                .and_then(|p| p.get("steamid"))
                .and_then(|s| s.as_str());
            if let (Some(prov), Some(pl)) = (provider_id, player_id) {
                if prov != pl {
                    continue;
                }
            }

            let round_num = json
                .get("map")
                .and_then(|m| m.get("round"))
                .and_then(|r| r.as_u64())
                .unwrap_or(last_round_num);

            if round_num != last_round_num {
                last_round_num = round_num;
                last_round_kills = 0;
            }

            let round_kills = json
                .get("player")
                .and_then(|p| p.get("state"))
                .and_then(|s| s.get("round_kills"))
                .and_then(|k| k.as_u64())
                .unwrap_or(0);

            // Every kill feeds the window; a lone kill is dropped unless a second follows.
            if round_kills > last_round_kills {
                last_round_kills = round_kills;
                if get_replay_status(&app).active {
                    request_auto_clip(
                        &app,
                        &cooldown_guard,
                        settings.capture.auto_clip_cooldown_secs.max(10) as u64,
                        "Counter-Strike 2".to_string(),
                        kill_chain_label(round_kills),
                        round_kills as u32,
                        2,
                        Duration::from_millis(4000),
                    );
                }
            }
        }
    });
}

fn start_dota2_gsi_listener(app: AppHandle, cooldown_guard: CooldownGuard) {
    std::thread::spawn(move || {
        let Ok(listener) = TcpListener::bind("127.0.0.1:47893") else {
            return;
        };

        let mut prev_kills: Option<u64> = None;
        let mut recent_kill_times: Vec<Instant> = Vec::new();
        let mut last_streak: u64 = 0;

        for stream in listener.incoming().flatten() {
            let mut stream = stream;
            let _ = stream.set_read_timeout(Some(Duration::from_millis(1200)));

            let body_opt = read_http_post_body(&mut stream);
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n");

            let Some(body) = body_opt else {
                continue;
            };

            let settings = load_settings(&app);
            if !settings.capture.enabled || !settings.capture.auto_clip_dota2_gsi {
                continue;
            }

            let Ok(json) = serde_json::from_str::<serde_json::Value>(&body) else {
                continue;
            };

            let provider_id = json
                .get("provider")
                .and_then(|p| p.get("steamid"))
                .and_then(|s| s.as_str());
            let player_id = json
                .get("player")
                .and_then(|p| p.get("steamid"))
                .and_then(|s| s.as_str());
            if let (Some(prov), Some(pl)) = (provider_id, player_id) {
                if prov != pl {
                    continue;
                }
            }

            let Some(player) = json.get("player") else {
                continue;
            };
            let kills = player.get("kills").and_then(|v| v.as_u64()).unwrap_or(0);
            let streak = player
                .get("kill_streak")
                .and_then(|v| v.as_u64())
                .unwrap_or(0);

            if let Some(pk) = prev_kills {
                if kills < pk {
                    // New match started
                    recent_kill_times.clear();
                    last_streak = 0;
                } else if kills > pk {
                    let delta = (kills - pk) as usize;
                    let now = Instant::now();
                    for _ in 0..delta {
                        recent_kill_times.push(now);
                    }
                    recent_kill_times
                        .retain(|t| t.elapsed() <= Duration::from_secs(14));

                    let chain = recent_kill_times.len() as u32;
                    let mut trigger: (String, u32) = match chain {
                        5.. => ("Rampage".to_string(), chain),
                        4 => ("Ultra Kill".to_string(), 4),
                        3 => ("Triple Kill".to_string(), 3),
                        2 => ("Double Kill".to_string(), 2),
                        _ => ("Kill".to_string(), 1),
                    };
                    if chain < 2 && streak > last_streak {
                        let streak_label = match streak {
                            6 => Some("Monster Kill"),
                            8 => Some("Godlike"),
                            10.. => Some("Beyond Godlike"),
                            _ => None,
                        };
                        if let Some(l) = streak_label {
                            trigger = (l.to_string(), 2);
                        }
                    }
                    last_streak = streak;

                    if get_replay_status(&app).active {
                        request_auto_clip(
                            &app,
                            &cooldown_guard,
                            settings.capture.auto_clip_cooldown_secs.max(10) as u64,
                            "Dota 2".to_string(),
                            trigger.0,
                            trigger.1,
                            2,
                            Duration::from_millis(4000),
                        );
                    }
                }
            }
            prev_kills = Some(kills);
        }
    });
}

pub fn install_cs2_gsi_config() -> Result<String, String> {
    let cs2_dir = scan_steam_games()
        .into_iter()
        .find(|g| g.id == "730")
        .and_then(|g| g.install_dir)
        .ok_or_else(|| "Counter-Strike 2 (AppID 730) non détecté localement".to_string())?;

    let cfg_dir = PathBuf::from(&cs2_dir).join("game").join("csgo").join("cfg");
    if !cfg_dir.exists() {
        return Err("Dossier game/csgo/cfg introuvable pour CS2".to_string());
    }

    let cfg_path = cfg_dir.join("gamestate_integration_steamlauncher.cfg");
    let content = r#""SteamLauncher Auto-Clip"
{
    "uri" "http://127.0.0.1:47892"
    "timeout" "5.0"
    "buffer" "0.1"
    "throttle" "0.5"
    "heartbeat" "30.0"
    "data"
    {
        "provider" "1"
        "map" "1"
        "round" "1"
        "player_id" "1"
        "player_state" "1"
    }
}
"#;
    fs::write(&cfg_path, content)
        .map_err(|e| format!("Impossible d'écrire la config GSI: {e}"))?;
    Ok(cfg_path.to_string_lossy().to_string())
}

pub fn install_dota2_gsi_config() -> Result<String, String> {
    let dota_dir = scan_steam_games()
        .into_iter()
        .find(|g| g.id == "570")
        .and_then(|g| g.install_dir)
        .ok_or_else(|| "Dota 2 (AppID 570) non détecté localement".to_string())?;

    let cfg_dir = PathBuf::from(&dota_dir)
        .join("game")
        .join("dota")
        .join("cfg")
        .join("gamestate_integration");
    fs::create_dir_all(&cfg_dir)
        .map_err(|e| format!("Impossible de créer le dossier gamestate_integration: {e}"))?;

    let cfg_path = cfg_dir.join("gamestate_integration_steamlauncher.cfg");
    let content = r#""SteamLauncher Dota 2 Auto-Clip"
{
    "uri" "http://127.0.0.1:47893"
    "timeout" "5.0"
    "buffer" "0.1"
    "throttle" "0.5"
    "heartbeat" "30.0"
    "data"
    {
        "provider" "1"
        "map" "1"
        "player" "1"
    }
}
"#;
    fs::write(&cfg_path, content)
        .map_err(|e| format!("Impossible d'écrire la config GSI Dota 2: {e}"))?;
    Ok(cfg_path.to_string_lossy().to_string())
}

fn name_matches_local_player(candidate: &str, active_player: Option<&str>) -> bool {
    let Some(local) = active_player else {
        // Fallback safely to false if active player name hasn't loaded yet
        return false;
    };
    let cand = candidate.trim();
    if cand.is_empty() {
        return false;
    }
    let local_base = local.split('#').next().unwrap_or(local).trim();
    cand.eq_ignore_ascii_case(local) || cand.eq_ignore_ascii_case(local_base)
}

/// Newest highlight involving the local player since the last poll, with its
/// priority (a Pentakill beats the Double Kill that preceded it).
fn poll_lol_live_events(
    seen_events: &mut HashSet<u64>,
    active_player_cache: &mut Option<String>,
) -> Option<(String, u32)> {
    let client = reqwest::Client::builder()
        .danger_accept_invalid_certs(true)
        .timeout(Duration::from_millis(900))
        .build()
        .ok()?;

    if active_player_cache.is_none() {
        let fetched_name: Option<String> = tauri::async_runtime::block_on(async {
            let resp = client
                .get("https://127.0.0.1:2999/liveclientdata/activeplayername")
                .send()
                .await
                .ok()?;
            if !resp.status().is_success() {
                return None;
            }
            resp.json::<String>().await.ok()
        });
        if let Some(name) = fetched_name.filter(|s| !s.trim().is_empty()) {
            *active_player_cache = Some(name);
        }
    }

    let json: serde_json::Value = tauri::async_runtime::block_on(async {
        let resp = client
            .get("https://127.0.0.1:2999/liveclientdata/eventdata")
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        resp.json::<serde_json::Value>().await.ok()
    })?;

    let events = json.get("Events")?.as_array()?;
    let initial_seed = seen_events.is_empty();
    let mut trigger: Option<(String, u32)> = None;
    let mut keep = |label: String, priority: u32| {
        if trigger.as_ref().is_none_or(|(_, p)| priority >= *p) {
            trigger = Some((label, priority));
        }
    };
    let local_name = active_player_cache.as_deref();

    for ev in events {
        let Some(eid) = ev.get("EventID").and_then(|v| v.as_u64()) else {
            continue;
        };
        if !seen_events.insert(eid) || initial_seed {
            continue;
        }

        let name = ev.get("EventName").and_then(|v| v.as_str()).unwrap_or("");
        let killer = ev.get("KillerName").and_then(|v| v.as_str()).unwrap_or("");
        let recipient = ev.get("Recipient").and_then(|v| v.as_str()).unwrap_or("");
        let assisted = ev
            .get("Assisters")
            .and_then(|a| a.as_array())
            .map(|arr| {
                arr.iter().any(|x| {
                    x.as_str()
                        .map(|s| name_matches_local_player(s, local_name))
                        .unwrap_or(false)
                })
            })
            .unwrap_or(false);

        match name {
            "Multikill" => {
                if name_matches_local_player(killer, local_name) {
                    let streak = ev.get("KillStreak").and_then(|v| v.as_u64()).unwrap_or(2);
                    let label = match streak {
                        2 => "Double Kill".to_string(),
                        3 => "Triple Kill".to_string(),
                        4 => "Quadra Kill".to_string(),
                        5 => "Pentakill".to_string(),
                        k => format!("{k} Kills"),
                    };
                    keep(label, streak as u32);
                }
            }
            "FirstBlood" => {
                if name_matches_local_player(recipient, local_name)
                    || name_matches_local_player(killer, local_name)
                {
                    keep("First Blood".to_string(), 2);
                }
            }
            "BaronKill" => {
                if name_matches_local_player(killer, local_name) || assisted {
                    keep("Baron Nashor".to_string(), 2);
                }
            }
            "DragonKill" => {
                if name_matches_local_player(killer, local_name) || assisted {
                    keep("Dragon".to_string(), 1);
                }
            }
            "Ace" => {
                keep("ACE".to_string(), 3);
            }
            _ => {}
        }
    }
    trigger
}

/// Kills detected in the current match (VALORANT kill feed), for the recap.
static MATCH_KILLS: AtomicU32 = AtomicU32::new(0);

/// Appends one line to `.ocr/ocr.log` (what each scanned segment read), so a
/// missed auto-clip can be explained. Trimmed past 512 KB.
fn ocr_debug_log(dir: &Path, line: &str) {
    let path = dir.join("ocr.log");
    if fs::metadata(&path).map(|m| m.len() > 512 * 1024).unwrap_or(false) {
        let _ = fs::remove_file(&path);
    }
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "{} {line}", today_ymd_hms());
    }
}

fn today_ymd_hms() -> String {
    let (date, hhmm) = current_local_date_time();
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() % 60).unwrap_or(0);
    format!("{date} {hhmm}:{secs:02}")
}

fn spawn_ocr_worker(app: AppHandle, cooldown_guard: CooldownGuard) -> SyncSender<OcrJob> {
    let (tx, rx) = mpsc::sync_channel::<OcrJob>(16);
    std::thread::spawn(move || {
        let mut feed = crate::valorant::KillFeedTracker::default();
        let mut kill_times: Vec<Instant> = Vec::new();
        while let Ok(job) = rx.recv() {
            if !job.ts_path.exists() {
                continue;
            }
            let is_valorant = job.game_name.to_ascii_lowercase().contains("valorant");
            let player = if is_valorant {
                crate::valorant::local_player().map(|(name, _)| name)
            } else {
                None
            };
            let frames = ocr::extract_scan_frames(&job.ts_path, &job.ocr_tmp_dir, &job.game_name, player.is_some());

            let mut detected_trigger: Option<String> = None;
            for frame_path in &frames.hud {
                if let Some(txt) = ocr::ocr_image_file(frame_path) {
                    if let Some(lbl) = ocr::match_highlight_keyword(&job.game_name, &txt) {
                        detected_trigger = Some(lbl);
                        break;
                    }
                }
            }

            // VALORANT: each of the player's kills in the kill feed.
            let mut new_kills = 0;
            let mut feed_text = String::new();
            if let Some(player) = player.as_deref() {
                // Event time: when this segment was being recorded.
                let age = job.segment_time.elapsed().unwrap_or_default();
                let at = Instant::now().checked_sub(age).unwrap_or_else(Instant::now);
                for frame in &frames.feed {
                    let words: Vec<ocr::OcrWord> = frame.iter().flat_map(|p| ocr::ocr_image_words(p)).collect();
                    if feed_text.is_empty() {
                        feed_text = words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
                    }
                    new_kills += feed.new_kills(&crate::valorant::kill_feed_victims(&words, player), at);
                }
                if new_kills > 0 {
                    MATCH_KILLS.fetch_add(new_kills, Ordering::Relaxed);
                    kill_times.extend(std::iter::repeat_n(at, new_kills as usize));
                }
            }
            for p in frames.hud.iter().chain(frames.feed.iter().flatten()) {
                let _ = fs::remove_file(p);
            }
            ocr_debug_log(
                &job.ocr_tmp_dir,
                &format!(
                    "{} | {} | feed: {feed_text} | kills +{new_kills} | banner: {}",
                    job.game_name,
                    job.ts_path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default(),
                    detected_trigger.as_deref().unwrap_or("-")
                ),
            );

            if !get_replay_status(&app).active {
                continue;
            }
            if new_kills > 0 {
                // Kills less than 20 s apart chain: Double, Triple, Quadra, ACE.
                let now = Instant::now();
                kill_times.retain(|t| now.duration_since(*t) < Duration::from_secs(20));
                let chain = kill_times.len() as u64;
                request_auto_clip(
                    &app,
                    &cooldown_guard,
                    job.cooldown_secs,
                    job.game_name.clone(),
                    kill_chain_label(chain),
                    chain as u32,
                    2,
                    Duration::from_millis(1500),
                );
            }
            // The scanned segment is already finished: little post-roll needed.
            if let Some(trigger) = detected_trigger {
                request_auto_clip(
                    &app,
                    &cooldown_guard,
                    job.cooldown_secs,
                    job.game_name,
                    trigger,
                    6,
                    1,
                    Duration::from_millis(1500),
                );
            }
        }
    });
    tx
}

/// End-of-match recap: clips saved during the match (and kills read from the
/// VALORANT kill feed), shown in game and in Kuro.
fn emit_match_summary(app: &AppHandle, game: &str, with_kills: bool) {
    let (clips, autos) = crate::capture::take_match_clip_counts();
    let kills = MATCH_KILLS.swap(0, Ordering::Relaxed);
    let mut detail = format!("{clips} clip(s) dont {autos} auto");
    if with_kills {
        detail.push_str(&format!(" · {kills} kill(s) détecté(s)"));
    }
    overlay::show_overlay_notification(app, "clip", format!("Fin de partie · {game}"), detail.clone());
    let _ = app.emit(
        "capture-notice",
        NoticePayload {
            message: format!("Fin de partie · {game} : {detail}"),
            kind: "summary".to_string(),
            play_sound: false,
        },
    );
    record_engine_event(format!("Fin de partie {game} · {detail}"));
}

fn reset_match_counters() {
    let _ = crate::capture::take_match_clip_counts();
    MATCH_KILLS.store(0, Ordering::Relaxed);
}

pub fn start_background_watcher(app: AppHandle) {
    let cooldown_guard: CooldownGuard = Arc::new(Mutex::new(None));
    start_cs2_gsi_listener(app.clone(), Arc::clone(&cooldown_guard));
    start_dota2_gsi_listener(app.clone(), Arc::clone(&cooldown_guard));
    let ocr_tx = spawn_ocr_worker(app.clone(), Arc::clone(&cooldown_guard));

    std::thread::spawn(move || {
        let mut active_secs: HashMap<String, u64> = HashMap::new();
        let mut game_started_at: HashMap<String, Instant> = HashMap::new();
        let mut active_tracked_sessions: HashMap<String, (u64, String, String, String)> =
            HashMap::new();
        let mut stat_mtimes: HashMap<String, SystemTime> = HashMap::new();
        let mut scanned_segments: HashMap<String, SystemTime> = HashMap::new();
        let mut lol_seen_events: HashSet<u64> = HashSet::new();
        let mut lol_active_player: Option<String> = None;
        let mut auto_started_replay = false;
        let mut was_game_running = false;
        let mut cached_games: Vec<Game> = Vec::new();
        let mut cached_games_at: Option<Instant> = None;
        let mut last_cloud_sync = Instant::now() - Duration::from_secs(60);
        // Match bracketing for the end-of-match recap.
        let mut session_game: Option<String> = None;
        let mut session_started: Option<Instant> = None;
        let mut valorant_state: Option<String> = None;
        let mut audio_retries = 0u32;
        let mut last_audio_retry: Option<Instant> = None;

        loop {
            std::thread::sleep(Duration::from_secs(5));

            let (running_ids, running_pids) = collect_running_games_and_pids(&app);
            let external_game = detect_active_external_game();
            let any_game_running = !running_ids.is_empty() || external_game.is_some();

            let mut settings = load_settings(&app);
            let cooldown_secs = settings.capture.auto_clip_cooldown_secs.max(10) as u64;

            // 1. Replay buffer lifecycle: start when a game is detected, stop when the
            // game closes, and retry once for system audio if the silent desktop start
            // did not acquire a loopback source. The master switch remains authoritative.
            if settings.capture.enabled && (settings.capture.auto_record_on_game || auto_started_replay) {
                let status = get_replay_status(&app);
                if any_game_running
                    && status.active
                    && !status.audio_active
                    && !settings.capture.audio_device.eq_ignore_ascii_case("none")
                    && audio_retries < 3
                    && last_audio_retry.is_none_or(|t| t.elapsed() >= Duration::from_secs(60))
                {
                    audio_retries += 1;
                    last_audio_retry = Some(Instant::now());
                    stop_replay_buffer_process();
                    if start_replay_buffer(&app).is_ok() {
                        auto_started_replay = true;
                    }
                    let _ = app.emit("replay-status-changed", get_replay_status(&app));
                }
                if any_game_running && !status.active {
                    if start_replay_buffer(&app).is_ok() {
                        auto_started_replay = true;
                        let _ = app.emit("replay-status-changed", get_replay_status(&app));
                    }
                } else if !any_game_running && auto_started_replay && status.active {
                    stop_replay_buffer_process();
                    auto_started_replay = false;
                    let _ = app.emit("replay-status-changed", get_replay_status(&app));
                }
            } else if !settings.capture.enabled && auto_started_replay {
                // Capture settings can be toggled while a game is running.
                stop_replay_buffer_process();
                auto_started_replay = false;
                let _ = app.emit("replay-status-changed", get_replay_status(&app));
            }

            // Finalize sessions as soon as their process disappears. This keeps
            // the complete duration on the owning PC and gives cloud sync one stable row.
            let stopped_ids: Vec<String> = active_tracked_sessions.keys()
                .filter(|id| !running_ids.contains(*id))
                .cloned()
                .collect();
            let mut finalized_any = false;
            for id in stopped_ids {
                if let Some((started_at, game_name, session_date, session_time)) =
                    active_tracked_sessions.remove(&id)
                {
                    let elapsed_seconds = game_started_at.remove(&id)
                        .map(|started| started.elapsed().as_secs())
                        .unwrap_or(0);
                    active_secs.remove(&id);

                    // The minute display is rounded down consistently with the live
                    // watcher; very short launches still count as one minute.
                    let final_minutes = (elapsed_seconds / 60).max(1)
                        .min(u32::MAX as u64) as u32;
                    let (device_id, device_name) = local_device_identity(&settings.device_name);
                    let session_id = local_session_identity(&device_id, &id, started_at);
                    if let Some(existing) = settings.tracked_sessions.iter_mut()
                        .find(|session| session.session_id == session_id
                            || (session.game_id == id && session.started_at == started_at))
                    {
                        if final_minutes > existing.duration_mins {
                            let delta = final_minutes - existing.duration_mins;
                            existing.duration_mins = final_minutes;
                            let days = settings.game_daily_playtime.entry(id.clone()).or_default();
                            let minutes = days.entry(session_date.clone()).or_insert(0);
                            *minutes = minutes.saturating_add(delta);
                        }
                        existing.device_id = device_id.clone();
                        existing.device_name = device_name.clone();
                    } else {
                        let game = cached_games.iter().find(|game| game.id == id);
                        settings.tracked_sessions.push(crate::models::PlaySession {
                            session_id,
                            device_id: device_id.clone(),
                            device_name: device_name.clone(),
                            game_id: id.clone(),
                            game_name: game.map(|game| game.name.clone()).unwrap_or(game_name),
                            hero_url: game.map(|game| remote_art_url(&game.hero_url)).unwrap_or_default(),
                            logo_url: game.map(|game| remote_art_url(&game.logo_url)).unwrap_or_default(),
                            cover_url: game.map(|game| remote_art_url(&game.cover_url)).unwrap_or_default(),
                            icon_url: game.map(|game| remote_art_url(&game.icon_url)).unwrap_or_default(),
                            date: session_date.clone(),
                            start_time: session_time,
                            duration_mins: final_minutes,
                            started_at,
                        });
                        let days = settings.game_daily_playtime.entry(id.clone()).or_default();
                        let minutes = days.entry(session_date).or_insert(0);
                        *minutes = minutes.saturating_add(final_minutes);
                    }
                    if elapsed_seconds > 0 {
                        let last_played = settings.game_last_played.entry(id.clone()).or_insert(0);
                        *last_played = (*last_played).max(started_at.saturating_add(elapsed_seconds));
                    }
                    finalized_any = true;
                }
            }

            if finalized_any {
                if let Err(error) = save_settings_to_disk(&app, &settings) {
                    eprintln!("Game Launcher session finalization: {error}");
                } else {
                    let _ = app.emit("playtime-updated", ());
                }
                if settings.sync_mode == "custom" {
                    last_cloud_sync = Instant::now();
                    let sync_app = app.clone();
                    std::thread::spawn(move || {
                        // Give Steam a moment to flush its final localconfig counters.
                        std::thread::sleep(Duration::from_secs(2));
                        tauri::async_runtime::spawn(async move {
                            if let Err(error) = crate::auth::sync_play_sessions(sync_app).await {
                                eprintln!("Game Launcher close sync: {error}");
                            }
                        });
                    });
                }
            }

            if !any_game_running && settings.sync_mode == "custom"
                && last_cloud_sync.elapsed() >= Duration::from_secs(60)
            {
                last_cloud_sync = Instant::now();
                let sync_app = app.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(error) = crate::auth::sync_play_sessions(sync_app).await {
                        eprintln!("Game Launcher idle sync: {error}");
                    }
                });
            }

            if !any_game_running {
                if was_game_running {
                    // The real-time loop re-boosts on its own if another fullscreen game is up.
                    let _ = optimizer::restore_after_game();
                    was_game_running = false;
                    // Games without a match API: the session ends when the game closes.
                    if let (Some(game), Some(started)) = (session_game.take(), session_started.take()) {
                        if valorant_state.is_none() && started.elapsed() >= Duration::from_secs(120) {
                            emit_match_summary(&app, &game, false);
                        }
                    }
                    valorant_state = None;
                    audio_retries = 0;
                }
                set_active_game_telemetry(None);
                if settings.discord_rpc_show_idle && !settings.discord_rpc_only_selected_games {
                    crate::discord_rpc::sync_discord_presence(
                        settings.discord_rpc_enabled,
                        &settings.discord_client_id,
                        None,
                    );
                } else {
                    crate::discord_rpc::disconnect_discord_rpc();
                }
                active_secs.clear();
                game_started_at.clear();
                active_tracked_sessions.clear();
                stat_mtimes.clear();
                scanned_segments.clear();
                lol_seen_events.clear();
                lol_active_player = None;
                continue;
            }
            was_game_running = true;

            // Refresh cached games at most every 60s
            let cache_stale = cached_games_at
                .map(|t| t.elapsed() >= Duration::from_secs(60))
                .unwrap_or(true);
            if cache_stale || cached_games.is_empty() {
                cached_games = get_games(app.clone());
                cached_games_at = Some(Instant::now());
            }

            let active_game_obj = running_ids
                .first()
                .and_then(|id| cached_games.iter().find(|g| &g.id == id));
            let active_game_name = active_game_obj
                .map(|g| g.name.clone())
                .or_else(|| external_game.clone());
            let active_game_exe = active_game_obj.and_then(|g| g.exe_path.clone());
            let active_override = active_game_obj
                .and_then(|g| settings.game_boost_profiles.get(&g.id))
                .map(|s| s.as_str());

            if session_game.is_none() {
                session_game = active_game_name.clone();
                session_started = Some(Instant::now());
                reset_match_counters();
            }

            // VALORANT: the Riot Client says when a match starts and ends.
            let is_valorant = active_game_name
                .as_deref()
                .is_some_and(|n| n.to_ascii_lowercase().contains("valorant"));
            let mut in_match = true;
            if is_valorant {
                let state = crate::valorant::session_loop_state();
                let was_in_game = valorant_state.as_deref() == Some("INGAME");
                let now_in_game = state.as_deref() == Some("INGAME");
                if now_in_game && !was_in_game {
                    reset_match_counters();
                } else if was_in_game && state.is_some() && !now_in_game {
                    emit_match_summary(&app, "VALORANT", true);
                }
                // Unknown state (API unreachable): keep scanning rather than miss kills.
                in_match = now_in_game || state.is_none();
                if state.is_some() {
                    valorant_state = state;
                }
            }

            set_active_game_telemetry(active_game_name.clone());
            let rpc_profile = active_game_obj.and_then(|game| settings.game_discord_rpc_profiles.get(&game.id));
            let rpc_game_allowed = !settings.discord_rpc_only_selected_games || active_game_obj
                .map(|game| settings.discord_rpc_selected_games.iter().any(|id| id == &game.id))
                .unwrap_or(false);
            if rpc_game_allowed {
                crate::discord_rpc::sync_discord_presence_with_profile(settings.discord_rpc_enabled, &settings.discord_client_id, active_game_name.as_deref(), rpc_profile);
            } else {
                crate::discord_rpc::disconnect_discord_rpc();
            }
            if let Some(effective_boost) =
                optimizer::resolve_effective_boost_settings(&settings.boost, active_override)
            {
                if let Some(ref gname) = active_game_name {
                    optimizer::maintain_boost_for_running_game(
                        &effective_boost,
                        gname,
                        &running_pids,
                        active_game_exe.as_deref(),
                    );
                }
            }

            // 2. Live Per-Game Daily Playtime & Session Tracker
            let today = today_ymd();
            let mut dirty = false;
            for id in &running_ids {
                game_started_at.entry(id.clone()).or_insert_with(Instant::now);
                if !active_tracked_sessions.contains_key(id) {
                    let gname = cached_games
                        .iter()
                        .find(|g| &g.id == id)
                        .map(|g| g.name.clone())
                        .unwrap_or_else(|| id.clone());
                    let now_secs = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    let (loc_date, loc_hhmm) = current_local_date_time();
                    let (device_id, device_name) = local_device_identity(&settings.device_name);
                    let session_id = local_session_identity(&device_id, id, now_secs);
                    if !settings.tracked_sessions.iter().any(|session| session.session_id == session_id) {
                        let game = cached_games.iter().find(|game| &game.id == id);
                        settings.tracked_sessions.push(crate::models::PlaySession {
                            session_id,
                            device_id,
                            device_name,
                            game_id: id.clone(),
                            game_name: gname.clone(),
                            hero_url: game.map(|game| remote_art_url(&game.hero_url)).unwrap_or_default(),
                            logo_url: game.map(|game| remote_art_url(&game.logo_url)).unwrap_or_default(),
                            cover_url: game.map(|game| remote_art_url(&game.cover_url)).unwrap_or_default(),
                            icon_url: game.map(|game| remote_art_url(&game.icon_url)).unwrap_or_default(),
                            date: loc_date.clone(),
                            start_time: loc_hhmm.clone(),
                            duration_mins: 0,
                            started_at: now_secs,
                        });
                        dirty = true;
                    }
                    active_tracked_sessions
                        .insert(id.clone(), (now_secs, gname, loc_date, loc_hhmm));
                }

                let entry = active_secs.entry(id.clone()).or_insert(0);
                *entry += 5;
                if *entry >= 60 {
                    *entry -= 60;
                    let day_map = settings
                        .game_daily_playtime
                        .entry(id.clone())
                        .or_default();
                    let mins = day_map.entry(today.clone()).or_insert(0);
                    *mins = mins.saturating_add(1);

                    let act = settings.activity_log.entry(today.clone()).or_insert(0);
                    *act = act.saturating_add(1);

                    let now_secs = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    if now_secs > 0 {
                        settings.game_last_played.insert(id.clone(), now_secs);
                    }

                    if let Some((started_at, gname, s_date, s_time)) =
                        active_tracked_sessions.get(id)
                    {
                        if let Some(existing) = settings
                            .tracked_sessions
                            .iter_mut()
                            .find(|s| s.game_id == *id && s.started_at == *started_at)
                        {
                            existing.duration_mins = existing.duration_mins.saturating_add(1);
                        } else {
                            let (device_id, device_name) = local_device_identity(&settings.device_name);
                            settings.tracked_sessions.push(PlaySession {
                                session_id: local_session_identity(&device_id, id, *started_at),
                                device_id,
                                device_name,
                                game_id: id.clone(),
                                game_name: gname.clone(),
                                hero_url: cached_games.iter().find(|g| g.id == *id).map(|g| remote_art_url(&g.hero_url)).unwrap_or_default(),
                                logo_url: cached_games.iter().find(|g| g.id == *id).map(|g| remote_art_url(&g.logo_url)).unwrap_or_default(),
                                cover_url: cached_games.iter().find(|g| g.id == *id).map(|g| remote_art_url(&g.cover_url)).unwrap_or_default(),
                                icon_url: cached_games.iter().find(|g| g.id == *id).map(|g| remote_art_url(&g.icon_url)).unwrap_or_default(),
                                date: s_date.clone(),
                                start_time: s_time.clone(),
                                duration_mins: 1,
                                started_at: *started_at,
                            });
                            // Preserve the complete local session history for yearly summaries and CSV export.
                        }
                    }
                    dirty = true;
                }
            }
            active_secs.retain(|id, _| running_ids.contains(id));
            game_started_at.retain(|id, _| running_ids.contains(id));
            active_tracked_sessions.retain(|id, _| running_ids.contains(id));

            if dirty {
                let _ = save_settings_to_disk(&app, &settings);
                let _ = app.emit("playtime-updated", ());
            }

            let replay_active = get_replay_status(&app).active;
            if !replay_active {
                continue;
            }

            // Foreground guard ensures desktop videos / browsers never trigger OCR or Achievements
            let custom_exes: Vec<String> = settings
                .custom_games
                .iter()
                .map(|c| c.exe_path.clone())
                .collect();
            let game_focused = is_game_in_foreground(&cached_games, &custom_exes);

            // 3. Universal Steam Achievement Auto-Clipper (foreground + mid-session >= 20s only)
            if settings.capture.enabled && settings.capture.auto_clip_achievements && game_focused && !running_ids.is_empty() {
                if let (Some(steam_path), Some(acc)) =
                    (detect_steam_path(), detect_active_steam_account())
                {
                    let stats_dir = steam_path.join("appcache").join("stats");
                    for id in &running_ids {
                        if id.starts_with("epic_")
                            || id.starts_with("local_")
                            || is_external_launcher_id(id)
                        {
                            continue;
                        }
                        let elapsed_ok = game_started_at
                            .get(id)
                            .map(|t| t.elapsed() >= Duration::from_secs(20))
                            .unwrap_or(false);
                        if !elapsed_ok {
                            continue;
                        }

                        let bin_path = stats_dir.join(format!(
                            "UserGameStats_{}_{}.bin",
                            acc.account_id, id
                        ));
                        let Ok(meta) = fs::metadata(&bin_path) else {
                            continue;
                        };
                        let Ok(modified) = meta.modified() else {
                            continue;
                        };
                        match stat_mtimes.get(id) {
                            None => {
                                stat_mtimes.insert(id.clone(), modified);
                            }
                            Some(prev_mtime) if modified > *prev_mtime => {
                                stat_mtimes.insert(id.clone(), modified);
                                let gname = cached_games
                                    .iter()
                                    .find(|g| &g.id == id)
                                    .map(|g| g.name.clone())
                                    .unwrap_or_else(|| format!("Jeu {id}"));
                                request_auto_clip(
                                    &app,
                                    &cooldown_guard,
                                    cooldown_secs,
                                    gname,
                                    "Succès Steam".to_string(),
                                    2,
                                    1,
                                    Duration::from_millis(2500),
                                );
                            }
                            _ => {}
                        }
                    }
                }
            }

            // 4. Riot Official Live Client Data API (filtered strictly to local player)
            if settings.capture.enabled && settings.capture.auto_clip_lol_api
                && active_game_name.as_deref() == Some("League of Legends")
            {
                if let Some((label, priority)) =
                    poll_lol_live_events(&mut lol_seen_events, &mut lol_active_player)
                {
                    request_auto_clip(
                        &app,
                        &cooldown_guard,
                        cooldown_secs,
                        "League of Legends".to_string(),
                        label,
                        priority,
                        1,
                        Duration::from_millis(3500),
                    );
                }
            }

            // 5. Out-of-Band WinRT OCR Highlight Scanner queued to dedicated worker thread
            if settings.capture.enabled && settings.capture.auto_clip_ocr && game_focused && in_match {
                if let (Some(gname), Ok(buf_dir)) = (active_game_name.clone(), buffer_dir(&app)) {
                    let ocr_tmp_dir = buf_dir.join(".ocr");
                    if let Ok(entries) = fs::read_dir(&buf_dir) {
                        let mut finished: Vec<(SystemTime, String, PathBuf)> = entries
                            .flatten()
                            .filter_map(|e| {
                                let p = e.path();
                                if p.extension().and_then(|ext| ext.to_str()) != Some("ts") {
                                    return None;
                                }
                                let meta = e.metadata().ok()?;
                                if meta.len() < 4096 {
                                    return None;
                                }
                                let modified = meta.modified().ok()?;
                                // Only scan segments flushed >= 1.2s ago
                                if modified.elapsed().ok()? < Duration::from_millis(1200) {
                                    return None;
                                }
                                let fname = e.file_name().to_string_lossy().to_string();
                                Some((modified, fname, p))
                            })
                            .collect();

                        finished.sort_by_key(|(t, _, _)| *t);

                        // Every finished segment, oldest first: the loop runs every 5 s
                        // and segments last 3 s, so taking only the newest skipped
                        // ~40% of the footage (and the kills in it).
                        for (modified, fname, ts_path) in finished.into_iter().rev().take(3).rev() {
                            let already_scanned = scanned_segments
                                .get(&fname)
                                .map(|prev| *prev == modified)
                                .unwrap_or(false);
                            if already_scanned {
                                continue;
                            }
                            scanned_segments.insert(fname, modified);
                            let _ = ocr_tx.try_send(OcrJob {
                                ts_path,
                                ocr_tmp_dir: ocr_tmp_dir.clone(),
                                game_name: gname.clone(),
                                cooldown_secs,
                                segment_time: modified,
                            });
                        }
                    }
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn auto_clip_chain_upgrades_label_and_caps_delay() {
        let t0 = Instant::now();
        let mut p = PendingAutoClip {
            game: "Counter-Strike 2".to_string(),
            label: kill_chain_label(1),
            priority: 1,
            min_priority: 2,
            first_at: t0,
            due_at: t0 + Duration::from_secs(4),
        };
        // A lone kill is not worth a clip yet.
        assert!(p.priority < p.min_priority);

        extend_pending_clip(&mut p, t0 + Duration::from_secs(3), kill_chain_label(2), 2, 2, Duration::from_secs(4));
        assert_eq!(p.label, "Double Kill");
        assert_eq!(p.due_at, t0 + Duration::from_secs(7));

        // A late triple still upgrades, but the save never slips past the cap.
        extend_pending_clip(&mut p, t0 + Duration::from_secs(9), kill_chain_label(3), 3, 2, Duration::from_secs(4));
        assert_eq!(p.label, "Triple Kill");
        assert_eq!(p.due_at, t0 + AUTO_CLIP_MAX_CHAIN);

        // A weaker event never downgrades the label.
        extend_pending_clip(&mut p, t0 + Duration::from_secs(9), "Dragon".to_string(), 1, 1, Duration::from_secs(1));
        assert_eq!(p.label, "Triple Kill");
        assert!(p.priority >= p.min_priority);
    }

    struct ChunkReader {
        inner: Cursor<Vec<u8>>,
        max_chunk: usize,
    }

    impl Read for ChunkReader {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let cap = buf.len().min(self.max_chunk);
            self.inner.read(&mut buf[..cap])
        }
    }

    #[test]
    fn test_read_http_post_body_chunked_content_length() {
        let payload = br#"{"provider":{"steamid":"123"},"player":{"state":{"round_kills":3}}}"#;
        let req = format!(
            "POST / HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Length: {}\r\n\r\n{}",
            payload.len(),
            String::from_utf8_lossy(payload)
        );
        let mut reader = ChunkReader {
            inner: Cursor::new(req.into_bytes()),
            max_chunk: 7,
        };
        let body = read_http_post_body(&mut reader).expect("body");
        assert_eq!(body, String::from_utf8_lossy(payload));
    }
}
