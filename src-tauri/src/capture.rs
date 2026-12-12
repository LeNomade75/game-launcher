use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

use crate::commands::detect_active_game_name;
use crate::models::{CaptureItem, CaptureSettings, ClipMarker, ReplayStatus, ShareLinkResult};
use crate::overlay;
use crate::storage::load_settings;

const SEGMENT_SECS: u32 = 3;
const WASAPI_LOOPBACK_DEVICE: &str = "__wasapi_loopback__";

trait CommandNoWindow {
    fn no_window(&mut self) -> &mut Self;
}

impl CommandNoWindow for Command {
    fn no_window(&mut self) -> &mut Self {
        crate::platform::no_window(self)
    }
}

#[derive(Debug, Clone)]
struct PendingBookmark {
    recorded_at: SystemTime,
    label: String,
    kind: String,
}

struct ReplayState {
    child: Option<Child>,
    encoder: String,
    audio_active: bool,
    mic_active: bool,
    audio_device: String,
    audio_thread: Option<std::thread::JoinHandle<Result<(), String>>>,
    audio_thread_stop: Option<Arc<AtomicBool>>,
    #[cfg(target_os = "macos")]
    macos_session: Option<crate::macos_capture::MacCaptureSession>,
    buffer_dir: Option<PathBuf>,
    active_game: Option<String>,
    last_error: Option<String>,
    last_event: Option<String>,
    bookmarks: Vec<PendingBookmark>,
}

impl Default for ReplayState {
    fn default() -> Self {
        Self {
            child: None,
            encoder: String::new(),
            audio_active: false,
            mic_active: false,
            audio_device: String::new(),
            audio_thread: None,
            audio_thread_stop: None,
            #[cfg(target_os = "macos")]
            macos_session: None,
            buffer_dir: None,
            active_game: None,
            last_error: None,
            last_event: None,
            bookmarks: Vec::new(),
        }
    }
}

#[derive(Default)]
struct HotkeyRegistry {
    clip_shortcut: Option<Shortcut>,
    screenshot_shortcut: Option<Shortcut>,
    bookmark_shortcut: Option<Shortcut>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct CaptureMetaEntry {
    game_name: Option<String>,
    auto_captured: bool,
    trigger_label: Option<String>,
    #[serde(default)]
    pinned: bool,
    #[serde(default)]
    custom_title: Option<String>,
    #[serde(default)]
    markers: Vec<ClipMarker>,
    #[serde(default)]
    audio_tracks: Vec<String>,
}

static REPLAY_STATE: OnceLock<Mutex<ReplayState>> = OnceLock::new();
static HOTKEY_REGISTRY: OnceLock<Mutex<HotkeyRegistry>> = OnceLock::new();
static EXPORT_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
static FILE_SEQ: AtomicU64 = AtomicU64::new(1);
/// Serialises replay starts: auto-start and the game watcher can ask at the
/// same time, and two ffmpeg would then record into the same buffer.
static START_LOCK: Mutex<()> = Mutex::new(());
/// Clips saved since the current match started (all / automatic).
static MATCH_CLIPS: AtomicU32 = AtomicU32::new(0);
static MATCH_AUTO_CLIPS: AtomicU32 = AtomicU32::new(0);

/// Clips saved since the last call (all, automatic), resetting the counters.
pub fn take_match_clip_counts() -> (u32, u32) {
    (MATCH_CLIPS.swap(0, Ordering::Relaxed), MATCH_AUTO_CLIPS.swap(0, Ordering::Relaxed))
}
/// Label of the last pipeline that recorded successfully, tried first next time.
static LAST_GOOD_PIPELINE: Mutex<Option<String>> = Mutex::new(None);

fn state_mutex() -> &'static Mutex<ReplayState> {
    REPLAY_STATE.get_or_init(|| Mutex::new(ReplayState::default()))
}

fn hotkey_mutex() -> &'static Mutex<HotkeyRegistry> {
    HOTKEY_REGISTRY.get_or_init(|| Mutex::new(HotkeyRegistry::default()))
}

fn export_lock() -> &'static Mutex<()> {
    EXPORT_LOCK.get_or_init(|| Mutex::new(()))
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Clone, Serialize)]
struct CaptureNoticePayload {
    message: String,
    kind: String,
    play_sound: bool,
}

pub fn set_active_game_telemetry(game_name: Option<String>) {
    let mut guard = state_mutex().lock().unwrap_or_else(|e| e.into_inner());
    guard.active_game = game_name;
}

pub fn record_engine_event(event: String) {
    let mut guard = state_mutex().lock().unwrap_or_else(|e| e.into_inner());
    guard.last_event = Some(event);
}

pub fn add_timeline_bookmark(app: &AppHandle, label: Option<String>, kind: &str) {
    let now = SystemTime::now();
    let keep_window = Duration::from_secs(load_settings(app).capture.replay_duration as u64 + 20);
    let final_label = label
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Marqueur".to_string());

    let mut guard = state_mutex().lock().unwrap_or_else(|e| e.into_inner());
    guard.bookmarks.push(PendingBookmark {
        recorded_at: now,
        label: final_label.clone(),
        kind: kind.to_string(),
    });
    guard
        .bookmarks
        .retain(|b| b.recorded_at.elapsed().map(|d| d <= keep_window).unwrap_or(false));
    guard.last_event = Some(format!("Marqueur posé ({final_label})"));
    let game_sub = guard.active_game.clone().unwrap_or_else(|| "Session active".to_string());
    drop(guard);

    overlay::show_overlay_notification(
        app,
        "bookmark",
        format!("Marqueur posé · {final_label}"),
        game_sub,
    );
}

pub fn captures_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let settings = load_settings(app);
    let custom = settings.capture.custom_captures_dir.trim();
    if !custom.is_empty() {
        let dir = PathBuf::from(custom);
        if fs::create_dir_all(&dir).is_ok() {
            return Ok(dir);
        }
    }

    let base = app
        .path()
        .app_local_data_dir()
        .map_err(|e| format!("Impossible d'accéder au dossier local: {e}"))?;
    let dir = base.join("captures");
    fs::create_dir_all(&dir)
        .map_err(|e| format!("Impossible de créer le dossier captures: {e}"))?;
    Ok(dir)
}

pub fn buffer_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = captures_dir(app)?.join(".buffer");
    fs::create_dir_all(&dir)
        .map_err(|e| format!("Impossible de créer le dossier buffer: {e}"))?;
    Ok(dir)
}

fn load_meta_map(dir: &Path) -> HashMap<String, CaptureMetaEntry> {
    let path = dir.join("captures_meta.json");
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_meta_map(dir: &Path, map: &HashMap<String, CaptureMetaEntry>) {
    if let Ok(json) = serde_json::to_string_pretty(map) {
        let _ = fs::write(dir.join("captures_meta.json"), json);
    }
}

fn save_meta_entry(dir: &Path, filename: &str, entry: CaptureMetaEntry) {
    let mut map = load_meta_map(dir);
    map.insert(filename.to_string(), entry);
    save_meta_map(dir, &map);
}

fn remove_meta_entry(dir: &Path, filename: &str) {
    let mut map = load_meta_map(dir);
    if map.remove(filename).is_some() {
        save_meta_map(dir, &map);
    }
}

/// Probing spawns a process, and replay status is polled during games.
/// Cache both hits and misses briefly; the verified PATH may change while the app runs.
static FFMPEG_PROBE: Mutex<Option<(bool, Instant)>> = Mutex::new(None);

/// Clears the cached FFmpeg probe after installing or updating FFmpeg.
pub fn reset_ffmpeg_probe() {
    *FFMPEG_PROBE.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

pub fn is_ffmpeg_available() -> bool {
    let mut probe = FFMPEG_PROBE.lock().unwrap_or_else(|e| e.into_inner());
    match *probe {
        Some((ok, at)) if at.elapsed() < Duration::from_secs(10) => return ok,
        _ => {}
    }
    // This verifies the actual executable and, on Windows, recovers the user
    // install directory from HKCU\\Environment when the parent process has a stale PATH.
    let ok = crate::ffmpeg::is_available();
    *probe = Some((ok, Instant::now()));
    ok
}

/// Discovers all DirectShow audio capture devices available on Windows.
/// Captures a short sample from the selected DirectShow microphone and measures RMS.
#[cfg(target_os = "windows")]
pub fn microphone_input_level(device_name: &str) -> Result<f32, String> {
    let output = Command::new("ffmpeg")
        .args([
            "-hide_banner", "-loglevel", "error",
            "-f", "dshow", "-i", &format!("audio={device_name}"),
            "-t", "0.35", "-vn", "-ac", "1", "-ar", "16000",
            "-f", "f32le", "pipe:1",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .no_window()
        .output()
        .map_err(|error| format!("Impossible de démarrer le test micro FFmpeg : {error}"))?;
    if output.stdout.len() < 4 {
        let detail = String::from_utf8_lossy(&output.stderr);
        return Err(if detail.trim().is_empty() {
            "Aucun échantillon reçu du microphone. Vérifiez le périphérique et les autorisations Windows.".to_string()
        } else {
            format!("Capture du microphone impossible : {}", detail.trim())
        });
    }
    let mut sum = 0.0f64;
    let mut count = 0usize;
    for chunk in output.stdout.chunks_exact(4) {
        let sample = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        if sample.is_finite() {
            sum += (sample as f64) * (sample as f64);
            count += 1;
        }
    }
    if count == 0 {
        return Err("Le microphone n'a fourni aucun échantillon audio exploitable.".to_string());
    }
    Ok((sum / count as f64).sqrt().clamp(0.0, 1.0) as f32)
}

#[cfg(target_os = "windows")]
pub fn list_audio_devices() -> Vec<String> {
    let Ok(output) = Command::new("ffmpeg")
        .args(["-hide_banner", "-list_devices", "true", "-f", "dshow", "-i", "dummy"])
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .no_window()
        .output()
    else {
        return Vec::new();
    };

    let stderr = String::from_utf8_lossy(&output.stderr);
    let mut devices = Vec::new();
    for line in stderr.lines() {
        if !line.contains("(audio)") {
            continue;
        }
        if let Some(first_q) = line.find('"') {
            let rest = &line[first_q + 1..];
            if let Some(second_q) = rest.find('"') {
                let name = rest[..second_q].trim().to_string();
                if !name.is_empty() && !devices.contains(&name) {
                    devices.push(name);
                }
            }
        }
    }
    devices
}

#[cfg(target_os = "linux")]
pub fn list_audio_devices() -> Vec<String> {
    let Ok(output) = Command::new("pactl")
        .args(["list", "short", "sources"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
    else {
        return Vec::new();
    };
    let mut devices: Vec<String> = Vec::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        if let Some(name) = line.split('\t').nth(1) {
            let name = name.trim();
            if !name.is_empty() && !devices.iter().any(|d| d == name) {
                devices.push(name.to_string());
            }
        }
    }
    devices
}

#[cfg(target_os = "macos")]
pub fn list_audio_devices() -> Vec<String> {
    crate::macos_capture::list_microphone_devices()
}

#[cfg(all(not(target_os = "windows"), not(target_os = "linux"), not(target_os = "macos")))]
pub fn list_audio_devices() -> Vec<String> {
    Vec::new()
}

#[cfg(target_os = "linux")]
fn default_sink_monitor() -> Option<String> {
    let out = Command::new("pactl")
        .arg("get-default-sink")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let sink = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if sink.is_empty() {
        None
    } else {
        Some(format!("{sink}.monitor"))
    }
}

/// ffmpeg input args for the desktop video source.
fn video_input_args(fps: &str, draw_mouse: &str) -> Vec<String> {
    #[cfg(target_os = "linux")]
    {
        let display = std::env::var("DISPLAY").unwrap_or_else(|_| ":0".to_string());
        return vec![
            "-f".into(),
            "x11grab".into(),
            "-thread_queue_size".into(),
            "256".into(),
            "-framerate".into(),
            fps.into(),
            "-draw_mouse".into(),
            draw_mouse.into(),
            "-i".into(),
            display,
        ];
    }
    #[cfg(not(target_os = "linux"))]
    {
        vec![
            "-f".into(),
            "gdigrab".into(),
            "-thread_queue_size".into(),
            "256".into(),
            "-framerate".into(),
            fps.into(),
            "-draw_mouse".into(),
            draw_mouse.into(),
            "-i".into(),
            "desktop".into(),
        ]
    }
}

/// FFmpeg input args for one capture source (native WASAPI pipe, DirectShow, or PulseAudio/PipeWire).
fn audio_input_args(device: &str) -> Vec<String> {
    #[cfg(target_os = "windows")]
    {
        if device == WASAPI_LOOPBACK_DEVICE {
            return vec![
                "-thread_queue_size".into(),
                "512".into(),
                "-f".into(),
                "s16le".into(),
                "-ar".into(),
                "48000".into(),
                "-ac".into(),
                "2".into(),
                "-i".into(),
                "pipe:0".into(),
            ];
        }
    }
    #[cfg(target_os = "linux")]
    {
        vec![
            "-thread_queue_size".into(),
            "512".into(),
            "-f".into(),
            "pulse".into(),
            "-i".into(),
            device.to_string(),
        ]
    }
    #[cfg(not(target_os = "linux"))]
    {
        vec![
            "-f".into(),
            "dshow".into(),
            "-thread_queue_size".into(),
            "512".into(),
            "-audio_buffer_size".into(),
            "50".into(),
            "-i".into(),
            format!("audio={device}"),
        ]
    }
}

fn resolve_system_audio_device(requested: &str, available: &[String]) -> Option<String> {
    let req = requested.trim();
    if req.eq_ignore_ascii_case("none") {
        return None;
    }

    #[cfg(target_os = "windows")]
    if req.is_empty() || req.eq_ignore_ascii_case("auto") {
        // Capture the active Windows playback mix directly; no Stereo Mix device required.
        return Some(WASAPI_LOOPBACK_DEVICE.to_string());
    }

    if available.is_empty() {
        return None;
    }

    if !req.is_empty() && !req.eq_ignore_ascii_case("auto") {
        return available
            .iter()
            .find(|d| d.eq_ignore_ascii_case(req))
            .cloned();
    }

    #[cfg(target_os = "linux")]
    {
        if let Some(mon) = default_sink_monitor() {
            if available.iter().any(|d| d == &mon) {
                return Some(mon);
            }
        }
        if let Some(found) = available.iter().find(|d| d.ends_with(".monitor")) {
            return Some(found.clone());
        }
    }

    let priorities = [
        "virtual-audio-capturer",
        "stereo mix",
        "mixage stéréo",
        "what u hear",
        "cable output",
        "voicemeeter out 1",
    ];
    for needle in priorities {
        if let Some(found) = available
            .iter()
            .find(|d| d.to_ascii_lowercase().contains(needle))
        {
            return Some(found.clone());
        }
    }
    None
}

fn resolve_mic_device(requested: &str, available: &[String], sys_dev: Option<&str>) -> Option<String> {
    let req = requested.trim();
    if req.is_empty() || req.eq_ignore_ascii_case("none") || available.is_empty() {
        return None;
    }
    let found = available
        .iter()
        .find(|d| d.eq_ignore_ascii_case(req))
        .cloned()?;
    if sys_dev.map(|s| s.eq_ignore_ascii_case(&found)).unwrap_or(false) {
        return None;
    }
    Some(found)
}

fn clear_buffer_ts(dir: &Path) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("ts") {
                let _ = fs::remove_file(path);
            }
        }
    }
}

fn count_valid_ts_segments(dir: &Path) -> u32 {
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .filter(|e| {
            let p = e.path();
            p.extension().and_then(|ext| ext.to_str()) == Some("ts")
                && e.metadata().map(|m| m.len() > 2048).unwrap_or(false)
        })
        .count() as u32
}

pub fn get_replay_status(app: &AppHandle) -> ReplayStatus {
    let available = is_ffmpeg_available();
    let cap_cfg = load_settings(app).capture;

    let mut guard = state_mutex().lock().unwrap_or_else(|e| e.into_inner());
    let mut active = false;
    let mut child_exited = false;
    if let Some(child) = guard.child.as_mut() {
        match child.try_wait() {
            Ok(None) => active = true,
            _ => {
                guard.child = None;
                guard.encoder.clear();
                guard.audio_active = false;
                guard.mic_active = false;
                guard.audio_device.clear();
                child_exited = true;
            }
        }
    }
    let audio_thread_finished = guard
        .audio_thread
        .as_ref()
        .map(|thread| thread.is_finished())
        .unwrap_or(false);
    if child_exited || audio_thread_finished {
        if child_exited {
            if let Some(stop) = guard.audio_thread_stop.as_ref() {
                stop.store(true, Ordering::Release);
            }
        }
        if let Some(thread) = guard.audio_thread.take() {
            match thread.join() {
                Ok(Err(error)) => {
                    guard.audio_active = false;
                    guard.last_error = Some(format!("Capture audio WASAPI : {error}"));
                }
                Err(_) => {
                    guard.audio_active = false;
                    guard.last_error = Some("Le thread de capture audio WASAPI s’est interrompu.".into());
                }
                Ok(Ok(())) => {
                    guard.audio_active = false;
                }
            }
        }
        guard.audio_thread_stop = None;
    }

    #[cfg(target_os = "macos")]
    if child_exited {
        if let Some(session) = guard.macos_session.take() {
            if let Err(error) = session.stop() {
                guard.last_error = Some(error);
            }
        }
    }

    let buffered_secs = if active {
        if let Some(dir) = &guard.buffer_dir {
            (count_valid_ts_segments(dir) * SEGMENT_SECS).min(cap_cfg.replay_duration)
        } else {
            0
        }
    } else {
        0
    };

    ReplayStatus {
        active,
        encoder: guard.encoder.clone(),
        ffmpeg_available: available,
        replay_duration: cap_cfg.replay_duration,
        fps: cap_cfg.fps,
        clip_hotkey: cap_cfg.clip_hotkey,
        screenshot_hotkey: cap_cfg.screenshot_hotkey,
        bookmark_hotkey: cap_cfg.bookmark_hotkey,
        buffered_secs,
        audio_active: guard.audio_active,
        mic_active: guard.mic_active,
        audio_device: guard.audio_device.clone(),
        active_game: guard.active_game.clone(),
        last_error: guard.last_error.clone(),
        last_event: guard.last_event.clone(),
    }
}

pub fn stop_replay_buffer_process() {
    let mut guard = state_mutex().lock().unwrap_or_else(|e| e.into_inner());
    #[cfg(target_os = "macos")]
    if let Some(session) = guard.macos_session.take() {
        let _ = session.stop();
    }
    if let Some(stop) = guard.audio_thread_stop.take() {
        stop.store(true, Ordering::Release);
    }
    if let Some(mut child) = guard.child.take() {
        #[cfg(target_os = "macos")]
        {
            // Closing ScreenCaptureKit's FIFO writers lets FFmpeg flush its final
            // MPEG-TS segment. Give it a short graceful-exit window before killing it.
            let started = Instant::now();
            loop {
                match child.try_wait() {
                    Ok(Some(_)) => break,
                    Ok(None) if started.elapsed() < Duration::from_secs(5) => {
                        std::thread::sleep(Duration::from_millis(50));
                    }
                    _ => {
                        let _ = child.kill();
                        let _ = child.wait();
                        break;
                    }
                }
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
    if let Some(thread) = guard.audio_thread.take() {
        let _ = thread.join();
    }
    guard.encoder.clear();
    guard.audio_active = false;
    guard.mic_active = false;
    guard.audio_device.clear();
    guard.bookmarks.clear();
    if let Some(dir) = &guard.buffer_dir {
        clear_buffer_ts(dir);
    }
}

pub fn stop_replay_buffer(app: &AppHandle) -> ReplayStatus {
    stop_replay_buffer_process();
    get_replay_status(app)
}

fn quality_cq(quality: &str) -> &'static str {
    match quality {
        "high" => "19",
        "low" => "28",
        _ => "23",
    }
}

struct PipelineSpec {
    label: String,
    has_audio: bool,
    has_mic: bool,
    uses_wasapi_loopback: bool,
    args: Vec<String>,
}

fn encoder_candidates_for_codec(codec: &str, cq: &str) -> Vec<(&'static str, &'static str, Vec<String>)> {
    let mut list: Vec<(&'static str, &'static str, Vec<String>)> = Vec::new();
    match codec {
        "av1" => {
            list.push((
                "AV1 NVENC",
                "nvenc",
                vec![
                    "-c:v".into(),
                    "av1_nvenc".into(),
                    "-preset".into(),
                    "p1".into(),
                    "-tune".into(),
                    "ll".into(),
                    "-rc".into(),
                    "vbr".into(),
                    "-cq".into(),
                    cq.into(),
                ],
            ));
            list.push((
                "AV1 QSV",
                "qsv",
                vec![
                    "-c:v".into(),
                    "av1_qsv".into(),
                    "-preset".into(),
                    "veryfast".into(),
                    "-global_quality".into(),
                    cq.into(),
                ],
            ));
            list.push((
                "AV1 AMF",
                "amf",
                vec![
                    "-c:v".into(),
                    "av1_amf".into(),
                    "-quality".into(),
                    "speed".into(),
                ],
            ));
        }
        "hevc" => {
            list.push((
                "HEVC NVENC",
                "nvenc",
                vec![
                    "-c:v".into(),
                    "hevc_nvenc".into(),
                    "-preset".into(),
                    "p1".into(),
                    "-tune".into(),
                    "ll".into(),
                    "-rc".into(),
                    "vbr".into(),
                    "-cq".into(),
                    cq.into(),
                    "-bf".into(),
                    "0".into(),
                ],
            ));
            list.push((
                "HEVC QSV",
                "qsv",
                vec![
                    "-c:v".into(),
                    "hevc_qsv".into(),
                    "-preset".into(),
                    "veryfast".into(),
                    "-global_quality".into(),
                    cq.into(),
                ],
            ));
            list.push((
                "HEVC AMF",
                "amf",
                vec![
                    "-c:v".into(),
                    "hevc_amf".into(),
                    "-quality".into(),
                    "speed".into(),
                ],
            ));
        }
        _ => {}
    }

    // Universal H.264 hardware/software chain always included as reliable target & fallback
    list.push((
        "NVENC",
        "nvenc",
        vec![
            "-c:v".into(),
            "h264_nvenc".into(),
            "-preset".into(),
            "p1".into(),
            "-tune".into(),
            "ll".into(),
            "-rc".into(),
            "vbr".into(),
            "-cq".into(),
            cq.into(),
            "-bf".into(),
            "0".into(),
        ],
    ));
    list.push((
        "QSV",
        "qsv",
        vec![
            "-c:v".into(),
            "h264_qsv".into(),
            "-preset".into(),
            "veryfast".into(),
            "-global_quality".into(),
            cq.into(),
        ],
    ));
    list.push((
        "AMF",
        "amf",
        vec![
            "-c:v".into(),
            "h264_amf".into(),
            "-quality".into(),
            "speed".into(),
        ],
    ));
    list.push((
        "x264",
        "x264",
        vec![
            "-c:v".into(),
            "libx264".into(),
            "-preset".into(),
            "ultrafast".into(),
            "-tune".into(),
            "zerolatency".into(),
            "-crf".into(),
            cq.into(),
        ],
    ));
    list
}

#[cfg(target_os = "windows")]
fn primary_screen_height() -> Option<u32> {
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CYSCREEN};
    let h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
    u32::try_from(h).ok().filter(|h| *h > 0)
}

#[cfg(not(target_os = "windows"))]
fn primary_screen_height() -> Option<u32> {
    None
}

/// Audio part of the filter graph: `(input args, filter chains, output maps)`.
/// `first_idx` is the ffmpeg input index the first audio device will get.
fn audio_graph(
    first_idx: usize,
    sys: Option<&str>,
    mic: Option<&str>,
    mic_ns: bool,
) -> (Vec<String>, Vec<String>, Vec<String>) {
    let mic_filter = if mic_ns { ",highpass=f=80,afftdn=nf=-25" } else { "" };
    let norm = "aresample=async=1:first_pts=0,aformat=channel_layouts=stereo";
    let mut inputs = Vec::new();
    let mut next_idx = first_idx;
    let sys_idx = sys.map(|s| {
        inputs.extend(audio_input_args(s));
        next_idx += 1;
        next_idx - 1
    });
    let mic_idx = mic.map(|m| {
        inputs.extend(audio_input_args(m));
        next_idx
    });

    let chain = match (sys_idx, mic_idx) {
        (Some(si), Some(mi)) => format!(
            "[{si}:a]{norm}[sa];[{mi}:a]{norm}{mic_filter}[ma];[sa][ma]amix=inputs=2:duration=longest:dropout_transition=0[aout]"
        ),
        (Some(si), None) => format!("[{si}:a]{norm}[aout]"),
        (None, Some(mi)) => format!("[{mi}:a]{norm}{mic_filter}[aout]"),
        (None, None) => return (inputs, Vec::new(), Vec::new()),
    };
    let maps = ["-map", "[aout]", "-c:a", "aac", "-b:a", "160k", "-ac", "2"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    (inputs, vec![chain], maps)
}

/// Every capture pipeline worth trying, best first. On Windows:
/// 1. Desktop Duplication straight into the GPU encoder (zero-copy: frames never
///    leave VRAM, the Medal/ShadowPlay approach, near-zero CPU cost).
/// 2. Desktop Duplication with a CPU round-trip (needed for downscaling).
/// 3. GDI grab (legacy, slow; last resort).
///
/// Each is offered with system+mic audio, then system only, then video only, so
/// an audio driver problem never prevents recording.
fn build_video_pipelines(
    fps: u32,
    codec: &str,
    draw_mouse: &str,
    cq: &str,
    scale_opt: Option<&str>,
    sys_audio: Option<&str>,
    mic_audio: Option<&str>,
    mic_ns: bool,
) -> Vec<PipelineSpec> {
    let fps_str = fps.to_string();
    let encoders = encoder_candidates_for_codec(codec, cq);
    let mut out = Vec::new();

    let append_audio_mode = |list: &mut Vec<PipelineSpec>, sys: Option<&str>, mic: Option<&str>| {
        let has_audio = sys.is_some() || mic.is_some();
        let has_mic = mic.is_some();
        let uses_wasapi_loopback = sys == Some(WASAPI_LOOPBACK_DEVICE);

        #[cfg(target_os = "windows")]
        {
            let dda = format!("ddagrab=framerate={fps}:draw_mouse={draw_mouse}");
            let mut push_dda = |label: String, video_chain: String, enc_args: &Vec<String>| {
                let (inputs, mut fc_parts, maps) = audio_graph(0, sys, mic, mic_ns);
                fc_parts.insert(0, format!("{video_chain},setpts=PTS-STARTPTS[vout]"));
                let mut args = vec!["-init_hw_device".to_string(), "d3d11va".to_string()];
                args.extend(inputs);
                args.extend(["-filter_complex".into(), fc_parts.join(";")]);
                args.extend(["-map".into(), "[vout]".into()]);
                args.extend(maps);
                args.extend(enc_args.iter().cloned());
                list.push(PipelineSpec { label, has_audio, has_mic, uses_wasapi_loopback, args });
            };

            // 1) Zero-copy: NVENC and AMF take D3D11 textures directly; QSV maps them.
            if scale_opt.is_none() {
                for (enc_label, family, enc_args) in &encoders {
                    let chain = match *family {
                        "nvenc" | "amf" => dda.clone(),
                        "qsv" => format!("{dda},hwmap=derive_device=qsv,format=qsv"),
                        _ => continue,
                    };
                    push_dda(format!("DDA+{enc_label} zero-copy"), chain, enc_args);
                }
            }

            // 2) DDA with a CPU round-trip, for downscaling or encoders refusing GPU frames.
            for (enc_label, family, enc_args) in &encoders {
                let pix = if *family == "qsv" { "nv12" } else { "yuv420p" };
                let scale = scale_opt.map(|sc| format!("{sc},")).unwrap_or_default();
                let chain = format!("{dda},hwdownload,format=bgra,{scale}format={pix}");
                push_dda(format!("DDA+{enc_label}"), chain, enc_args);
            }
        }

        // 3) gdigrab (Windows) / x11grab (Linux).
        for (enc_label, family, enc_args) in &encoders {
            let mut args = video_input_args(&fps_str, draw_mouse);
            let (inputs, mut fc_parts, maps) = audio_graph(1, sys, mic, mic_ns);
            args.extend(inputs);
            let pix = if *family == "qsv" { "nv12" } else { "yuv420p" };
            let scale = scale_opt.map(|sc| format!("{sc},")).unwrap_or_default();
            fc_parts.insert(0, format!("[0:v]{scale}format={pix},setpts=PTS-STARTPTS[vout]"));
            args.extend(["-filter_complex".into(), fc_parts.join(";")]);
            args.extend(["-map".into(), "[vout]".into()]);
            args.extend(maps);
            args.extend(enc_args.iter().cloned());
            list.push(PipelineSpec {
                label: (*enc_label).to_string(),
                has_audio,
                has_mic,
                uses_wasapi_loopback,
                args,
            });
        }
    };

    if sys_audio.is_some() && mic_audio.is_some() {
        append_audio_mode(&mut out, sys_audio, mic_audio);
    }
    if sys_audio.is_some() {
        append_audio_mode(&mut out, sys_audio, None);
    } else if mic_audio.is_some() {
        append_audio_mode(&mut out, None, mic_audio);
    }
    // Always include video-only fallback so recording never fails due to audio driver errors
    append_audio_mode(&mut out, None, None);

    out
}

#[cfg(target_os = "windows")]
fn spawn_wasapi_loopback_capture(
    mut writer: std::process::ChildStdin,
    stop: Arc<AtomicBool>,
) -> std::thread::JoinHandle<Result<(), String>> {
    std::thread::spawn(move || {
        use std::io::Write;
        use wasapi::{
            AudioClient, Direction, SampleType, StreamMode, WaveFormat,
        };

        let com_result = wasapi::initialize_mta();
        if com_result.is_err() {
            return Err(format!("Initialisation COM/WASAPI impossible : {com_result:?}"));
        }

        let result = (|| -> Result<(), String> {
            // Windows captures the active render mix, then converts it to a stable
            // 48 kHz / stereo / signed 16-bit stream for FFmpeg's raw PCM demuxer.
            let mut client = AudioClient::new_default_device_client(Direction::Render)
                .map_err(|error| format!("Sortie audio Windows inaccessible : {error:?}"))?;
            let format = WaveFormat::new(16, 16, SampleType::Int, 48_000, 2, Some(3));
            let (default_period_hns, _) = client
                .get_device_period()
                .map_err(|error| format!("Lecture de la fréquence audio Windows impossible : {error:?}"))?;
            client
                .initialize_client(
                    &format,
                    Direction::Capture,
                    StreamMode::PollingShared {
                        autoconvert: true,
                        buffer_duration_hns: default_period_hns,
                    },
                    None,
                )
                .map_err(|error| format!("Démarrage WASAPI Loopback impossible : {error:?}"))?;

            let capture = client
                .get_audiocaptureclient()
                .map_err(|error| format!("Initialisation de la capture WASAPI impossible : {error:?}"))?;
            client
                .start_stream()
                .map_err(|error| format!("Impossible de démarrer le flux WASAPI : {error:?}"))?;

            let block_align = format.get_blockalign() as usize;
            let loop_result = loop {
                if stop.load(Ordering::Acquire) {
                    break Ok(());
                }
                let packet_frames = match capture.get_next_packet_size() {
                    Ok(size) => size,
                    Err(error) => break Err(format!("Lecture du tampon WASAPI impossible : {error:?}")),
                };

                if let Some(frames) = packet_frames.filter(|frames| *frames > 0) {
                    let Some(byte_capacity) = (frames as usize).checked_mul(block_align) else {
                        break Err("Taille de paquet WASAPI invalide.".into());
                    };
                    let mut packet = vec![0u8; byte_capacity];
                    let (frames_read, _) = match capture.read_from_device(&mut packet) {
                        Ok(data) => data,
                        Err(error) => break Err(format!("Lecture audio WASAPI impossible : {error:?}")),
                    };
                    let byte_count = (frames_read as usize).saturating_mul(block_align);
                    if byte_count > 0 {
                        if let Err(error) = writer.write_all(&packet[..byte_count]) {
                            if matches!(
                                error.kind(),
                                std::io::ErrorKind::BrokenPipe
                                    | std::io::ErrorKind::ConnectionReset
                                    | std::io::ErrorKind::NotConnected
                            ) {
                                break Ok(());
                            }
                            break Err(format!("Transmission audio vers FFmpeg impossible : {error}"));
                        }
                    }
                } else {
                    // Polling mode: leave the WASAPI engine time to produce its next packet.
                    std::thread::sleep(Duration::from_millis(3));
                }
            };

            drop(capture);
            let _ = client.stop_stream();
            loop_result
        })();

        // All WASAPI objects have been dropped before balancing COM initialization.
        unsafe { wasapi::deinitialize(); }
        result
    })
}

#[cfg(not(target_os = "windows"))]
fn spawn_wasapi_loopback_capture(
    _writer: std::process::ChildStdin,
    _stop: Arc<AtomicBool>,
) -> std::thread::JoinHandle<Result<(), String>> {
    std::thread::spawn(|| Err("WASAPI Loopback est disponible uniquement sous Windows.".into()))
}


#[cfg(target_os = "macos")]
fn macos_video_encoder_candidates(codec: &str, quality: &str) -> Vec<(String, Vec<String>)> {
    let bitrate = match quality {
        "high" => "14000k",
        "low" => "4500k",
        _ => "8000k",
    };
    let crf = quality_cq(quality);
    let mut candidates = Vec::new();

    if codec == "hevc" {
        candidates.push((
            "VideoToolbox HEVC".to_string(),
            vec![
                "-c:v".into(), "hevc_videotoolbox".into(),
                "-b:v".into(), bitrate.into(),
                "-realtime".into(), "1".into(),
                "-pix_fmt".into(), "nv12".into(),
            ],
        ));
    }
    if codec != "av1" {
        candidates.push((
            "VideoToolbox H.264".to_string(),
            vec![
                "-c:v".into(), "h264_videotoolbox".into(),
                "-b:v".into(), bitrate.into(),
                "-realtime".into(), "1".into(),
                "-allow_sw".into(), "1".into(),
                "-pix_fmt".into(), "nv12".into(),
            ],
        ));
    }
    candidates.push((
        "x264 (fallback)".to_string(),
        vec![
            "-c:v".into(), "libx264".into(),
            "-preset".into(), "ultrafast".into(),
            "-tune".into(), "zerolatency".into(),
            "-crf".into(), crf.into(),
            "-pix_fmt".into(), "yuv420p".into(),
        ],
    ));
    candidates
}

#[cfg(target_os = "macos")]
fn start_replay_buffer_macos(app: &AppHandle) -> Result<ReplayStatus, String> {
    use crate::macos_capture::{MacCapturePipes, MacCaptureSession};

    let _starting = START_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let current = get_replay_status(app);
    if current.active {
        return Ok(current);
    }

    let cap_cfg = load_settings(app).capture;
    let fps = match cap_cfg.fps {
        30 => 30,
        120 => 120,
        _ => 60,
    };
    let (width, height) = crate::macos_capture::display_dimensions(&cap_cfg.resolution)?;
    let capture_audio = !cap_cfg.audio_device.trim().eq_ignore_ascii_case("none");
    let microphone_name = cap_cfg.mic_device.trim();
    let microphone_source = if microphone_name.is_empty()
        || microphone_name.eq_ignore_ascii_case("none")
    {
        None
    } else {
        let spec = crate::macos_capture::microphone_spec(microphone_name)?;
        Some((microphone_name.to_string(), spec))
    };
    let capture_microphone = microphone_source.is_some();
    let segments = (cap_cfg.replay_duration / SEGMENT_SECS).max(4);
    let wrap_count = (segments + 3).to_string();
    let gop = fps.to_string();

    let buf_dir = buffer_dir(app)?;
    clear_buffer_ts(&buf_dir);
    let seg_pattern = buf_dir.join("seg_%03d.ts").to_string_lossy().to_string();
    let candidates = macos_video_encoder_candidates(&cap_cfg.codec, &cap_cfg.quality);
    let mut last_error = String::new();

    for (encoder_label, encoder_args) in candidates {
        let pipes = match MacCapturePipes::create(&buf_dir, capture_audio, capture_microphone) {
            Ok(pipes) => pipes,
            Err(error) => {
                last_error = error;
                break;
            }
        };
        let video_path = pipes.video_path().to_string_lossy().to_string();
        let audio_path = pipes.audio_path().map(|path| path.to_string_lossy().to_string());
        let microphone_path = pipes
            .microphone_path()
            .map(|path| path.to_string_lossy().to_string());

        let mut command = Command::new("ffmpeg");
        command.args(["-y", "-hide_banner", "-loglevel", "error"]);
        // Do not pass -thread_queue_size on macOS inputs: newer FFmpeg
        // versions reject it as an input option (it is no longer supported
        // for input queues). FFmpeg handles the two live inputs directly.
        command.args([
            "-f", "rawvideo",
            "-pixel_format", "nv12",
            "-video_size", &format!("{width}x{height}"),
            "-framerate", &fps.to_string(),
            "-i", &video_path,
        ]);
        let mut audio_input_indices: Vec<(usize, &'static str)> = Vec::new();
        let mut next_input_index = 1usize;
        if let Some(audio_path) = audio_path.as_ref() {
            command.args([
                "-f", "f32le",
                "-ar", "48000",
                "-ac", "2",
                "-i", audio_path,
            ]);
            audio_input_indices.push((next_input_index, "system"));
            next_input_index += 1;
        }
        if let (Some(microphone_path), Some((_, spec))) =
            (microphone_path.as_ref(), microphone_source.as_ref())
        {
            command.args([
                "-f",
                "f32le",
                "-ar",
                &spec.sample_rate.to_string(),
                "-ac",
                &spec.channels.to_string(),
                "-i",
                microphone_path,
            ]);
            audio_input_indices.push((next_input_index, "microphone"));
        }

        command.args(["-map", "0:v:0"]);
        // Keep each source as its own AAC stream. Do not use amix here:
        // the computer audio and microphone must remain independently
        // adjustable in the exported MP4.
        for (track_index, (input_index, source)) in audio_input_indices.iter().enumerate() {
            command.arg("-map").arg(format!("{input_index}:a:0"));

            let mut filters = Vec::new();
            if *source == "microphone" && cap_cfg.mic_noise_suppression {
                filters.extend(["highpass=f=80", "afftdn=nf=-25"]);
            }
            filters.extend([
                "aresample=48000:async=1:first_pts=0",
                "aformat=sample_fmts=fltp:channel_layouts=stereo",
            ]);
            command
                .arg(format!("-filter:a:{track_index}"))
                .arg(filters.join(","));

            let title = if *source == "system" {
                "Son de l'ordinateur"
            } else {
                "Microphone"
            };
            command
                .arg(format!("-metadata:s:a:{track_index}"))
                .arg(format!("title={title}"))
                .arg(format!("-metadata:s:a:{track_index}"))
                .arg(format!("handler_name={title}"));
        }
        if !audio_input_indices.is_empty() {
            command.args(["-c:a", "aac", "-b:a", "160k", "-ac:a", "2"]);
            command.args(["-disposition:a:0", "default"]);
        }
        command.args(&encoder_args);
        command.args([
            "-g", &gop,
            "-f", "segment",
            "-segment_time", &SEGMENT_SECS.to_string(),
            "-segment_wrap", &wrap_count,
            "-segment_format", "mpegts",
            "-reset_timestamps", "1",
            &seg_pattern,
        ]);
        command.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .no_window();

        let Ok(mut child) = command.spawn() else {
            last_error = format!("Impossible de démarrer FFmpeg avec {encoder_label}.");
            continue;
        };
        crate::platform::tie_to_app_lifetime(&child);

        // Drain FFmpeg stderr immediately: it may exit while the FIFO handshake
        // is still pending, and an unread stderr pipe can itself block the process.
        let stderr_tail = Arc::new(Mutex::new(String::new()));
        if let Some(stderr) = child.stderr.take() {
            let tail = Arc::clone(&stderr_tail);
            std::thread::spawn(move || {
                let reader = BufReader::new(stderr);
                for line in reader.lines().map_while(Result::ok) {
                    if let Ok(mut current) = tail.lock() {
                        if !current.is_empty() {
                            current.push('\n');
                        }
                        current.push_str(&line);

                        // Keep the diagnostic context, not only FFmpeg's final
                        // generic "Error opening input files" summary.
                        let lines: Vec<&str> = current.lines().collect();
                        if lines.len() > 12 {
                            *current = lines[lines.len() - 12..].join("\n");
                        }
                    }
                }
            });
        }

        let session = match MacCaptureSession::start(
            pipes,
            width,
            height,
            fps,
            cap_cfg.include_cursor,
            microphone_source.clone(),
            &mut child,
        ) {
            Ok(session) => session,
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                let ffmpeg_error = stderr_tail
                    .lock()
                    .map(|tail| tail.trim().to_string())
                    .unwrap_or_default();
                last_error = if ffmpeg_error.is_empty() {
                    error
                } else {
                    format!(
                        "{error} — FFmpeg ({width}x{height} à {fps} i/s, son système {}, micro {}) : {ffmpeg_error}",
                        if capture_audio { "activé" } else { "désactivé" },
                        if capture_microphone { "activé" } else { "désactivé" }
                    )
                };
                clear_buffer_ts(&buf_dir);
                continue;
            }
        };

        let mut healthy = false;
        for _ in 0..30 {
            std::thread::sleep(Duration::from_millis(200));
            match child.try_wait() {
                Ok(None) => {
                    if fs::read_dir(&buf_dir)
                        .ok()
                        .map(|entries| {
                            entries.flatten().any(|entry| {
                                entry.path().extension().and_then(|ext| ext.to_str()) == Some("ts")
                                    && entry.metadata().map(|meta| meta.len() > 4096).unwrap_or(false)
                            })
                        })
                        .unwrap_or(false)
                    {
                        healthy = true;
                        break;
                    }
                }
                _ => break,
            }
        }

        if healthy {
            let mut guard = state_mutex().lock().unwrap_or_else(|e| e.into_inner());
            guard.macos_session = Some(session);
            guard.child = Some(child);
            guard.encoder = encoder_label.clone();
            guard.audio_active = capture_audio;
            guard.mic_active = capture_microphone;
            guard.audio_device = match (capture_audio, microphone_source.as_ref()) {
                (true, Some((name, _))) => format!("Son du Mac + Microphone ({name})"),
                (true, None) => "Son système (ScreenCaptureKit)".into(),
                (false, Some((name, _))) => format!("Microphone ({name})"),
                (false, None) => String::new(),
            };
            guard.buffer_dir = Some(buf_dir);
            guard.last_error = None;
            guard.last_event = Some(format!("Replay macOS actif ({encoder_label})"));
            drop(guard);
            *LAST_GOOD_PIPELINE.lock().unwrap_or_else(|e| e.into_inner()) =
                Some(format!("macOS {encoder_label}"));
            return Ok(get_replay_status(app));
        }

        let _ = session.stop();
        let _ = child.kill();
        let _ = child.wait();
        if let Ok(tail) = stderr_tail.lock() {
            if !tail.trim().is_empty() {
                last_error = tail.trim().to_string();
            }
        }
        clear_buffer_ts(&buf_dir);
    }

    let message = if last_error.is_empty() {
        "Impossible de démarrer le Replay macOS. Vérifiez l'autorisation Enregistrement de l'écran et la présence des encodeurs FFmpeg.".to_string()
    } else {
        format!("Échec du Replay macOS : {last_error}")
    };
    let mut guard = state_mutex().lock().unwrap_or_else(|e| e.into_inner());
    guard.last_error = Some(message.clone());
    Err(message)
}
pub fn start_replay_buffer(app: &AppHandle) -> Result<ReplayStatus, String> {
    if !load_settings(app).capture.enabled {
        stop_replay_buffer_process();
        return Err("La capture est désactivée dans les paramètres".to_string());
    }
    if !is_ffmpeg_available() {
        let mut g = state_mutex().lock().unwrap_or_else(|e| e.into_inner());
        g.last_error = Some("FFmpeg introuvable dans le PATH système".to_string());
        return Err("FFmpeg introuvable dans le PATH système".to_string());
    }

    #[cfg(target_os = "macos")]
    {
        return start_replay_buffer_macos(app);
    }

    #[cfg(not(target_os = "macos"))]
    {
    let _starting = START_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let current = get_replay_status(app);
    if current.active {
        return Ok(current);
    }

    let cap_cfg = load_settings(app).capture;
    let fps = match cap_cfg.fps {
        30 => 30,
        120 => 120,
        _ => 60,
    };
    let gop_str = fps.to_string();
    let draw_mouse = if cap_cfg.include_cursor { "1" } else { "0" };
    let cq = quality_cq(&cap_cfg.quality);

    let segments = (cap_cfg.replay_duration / SEGMENT_SECS).max(4);
    let wrap_count = (segments + 3).to_string();

    let scale_opt = match cap_cfg.resolution.as_str() {
        "1440p" => Some((1440, "scale=-2:1440")),
        "1080p" => Some((1080, "scale=-2:1080")),
        "720p" => Some((720, "scale=-2:720")),
        _ => None,
    }
    // Scaling forces the CPU round-trip; skip it when the screen is no taller
    // than the target so capture stays zero-copy.
    .filter(|(h, _)| primary_screen_height().is_none_or(|screen| screen > *h))
    .map(|(_, filter)| filter);

    let buf_dir = buffer_dir(app)?;
    clear_buffer_ts(&buf_dir);
    let seg_pattern = buf_dir.join("seg_%03d.ts").to_string_lossy().to_string();

    let available_devs = list_audio_devices();
    let sys_audio = resolve_system_audio_device(&cap_cfg.audio_device, &available_devs);
    let mic_audio = resolve_mic_device(&cap_cfg.mic_device, &available_devs, sys_audio.as_deref());

    let pipelines = build_video_pipelines(
        fps,
        &cap_cfg.codec,
        draw_mouse,
        cq,
        scale_opt,
        sys_audio.as_deref(),
        mic_audio.as_deref(),
        cap_cfg.mic_noise_suppression,
    );

    let mut pipelines = pipelines;
    if let Some(good) = LAST_GOOD_PIPELINE.lock().unwrap_or_else(|e| e.into_inner()).clone() {
        // Stable: keeps that pipeline's audio variants in their usual order.
        pipelines.sort_by_key(|p| p.label != good);
    }

    let mut last_stderr_msg = String::new();
    let mut last_audio_error: Option<String> = None;

    for spec in pipelines {
        let mut cmd = Command::new("ffmpeg");
        cmd.args(["-y", "-hide_banner", "-loglevel", "error"]);
        cmd.args(&spec.args);
        cmd.args([
            "-g",
            &gop_str,
            "-f",
            "segment",
            "-segment_time",
            &SEGMENT_SECS.to_string(),
            "-segment_wrap",
            &wrap_count,
            "-segment_format",
            "mpegts",
            "-reset_timestamps",
            "1",
            &seg_pattern,
        ]);
        cmd.stdin(if spec.uses_wasapi_loopback { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .no_window();

        let Ok(mut child) = cmd.spawn() else {
            continue;
        };
        crate::platform::tie_to_app_lifetime(&child);

        let audio_thread_stop = if spec.uses_wasapi_loopback {
            Some(Arc::new(AtomicBool::new(false)))
        } else {
            None
        };
        let mut audio_thread = if spec.uses_wasapi_loopback {
            child.stdin.take().zip(audio_thread_stop.as_ref()).map(|(stdin, stop)| {
                spawn_wasapi_loopback_capture(stdin, Arc::clone(stop))
            })
        } else {
            None
        };
        if spec.uses_wasapi_loopback && audio_thread.is_none() {
            if let Some(stop) = audio_thread_stop.as_ref() {
                stop.store(true, Ordering::Release);
            }
            let _ = child.kill();
            let _ = child.wait();
            continue;
        }

        let stderr_tail = Arc::new(Mutex::new(String::new()));
        if let Some(stderr) = child.stderr.take() {
            let tail_clone = Arc::clone(&stderr_tail);
            std::thread::spawn(move || {
                let reader = BufReader::new(stderr);
                for line in reader.lines().map_while(Result::ok) {
                    if let Ok(mut g) = tail_clone.lock() {
                        *g = line;
                    }
                }
            });
        }

        let mut healthy = false;
        let mut exited_early = false;
        for _ in 0..18 {
            std::thread::sleep(Duration::from_millis(200));
            match child.try_wait() {
                Ok(None) => {
                    if fs::read_dir(&buf_dir)
                        .ok()
                        .map(|rd| {
                            rd.flatten().any(|e| {
                                e.path().extension().and_then(|x| x.to_str()) == Some("ts")
                                    && e.metadata().map(|m| m.len() > 4096).unwrap_or(false)
                            })
                        })
                        .unwrap_or(false)
                    {
                        healthy = true;
                        break;
                    }
                }
                _ => {
                    exited_early = true;
                    break;
                }
            }
        }

        if healthy {
            let audio_label = if spec.has_audio {
                if spec.uses_wasapi_loopback {
                    if spec.has_mic {
                        "WASAPI Loopback + Microphone".to_string()
                    } else {
                        "WASAPI Loopback".to_string()
                    }
                } else {
                    sys_audio.clone().or_else(|| mic_audio.clone()).unwrap_or_default()
                }
            } else {
                String::new()
            };
            let mut guard = state_mutex().lock().unwrap_or_else(|e| e.into_inner());
            guard.audio_thread = audio_thread.take();
            guard.audio_thread_stop = audio_thread_stop;
            guard.child = Some(child);
            guard.encoder = spec.label.clone();
            guard.audio_active = spec.has_audio;
            guard.mic_active = spec.has_mic;
            guard.audio_device = audio_label;
            guard.buffer_dir = Some(buf_dir);
            guard.last_error = if !spec.has_audio {
                last_audio_error
                    .as_ref()
                    .map(|error| format!("Audio système indisponible : {error}"))
            } else {
                None
            };
            guard.last_event = Some(format!(
                "Buffer actif ({}{}{})",
                spec.label,
                if spec.has_audio { " + Audio" } else { "" },
                if spec.has_mic { " + Micro" } else { "" }
            ));
            drop(guard);
            *LAST_GOOD_PIPELINE.lock().unwrap_or_else(|e| e.into_inner()) = Some(spec.label.clone());
            return Ok(get_replay_status(app));
        }

        if let Some(stop) = audio_thread_stop.as_ref() {
            stop.store(true, Ordering::Release);
        }
        if !exited_early {
            let _ = child.kill();
        }
        let _ = child.wait();
        if let Some(thread) = audio_thread.take() {
            match thread.join() {
                Ok(Err(error)) => {
                    last_audio_error = Some(error.clone());
                    last_stderr_msg = format!("WASAPI Loopback : {error}");
                },
                Err(_) => last_stderr_msg = "Le thread WASAPI Loopback s’est interrompu.".into(),
                Ok(Ok(())) => {}
            }
        }
        if let Ok(g) = stderr_tail.lock() {
            if last_stderr_msg.is_empty() && !g.trim().is_empty() {
                last_stderr_msg = g.trim().to_string();
            } else if last_stderr_msg.is_empty() && !exited_early {
                last_stderr_msg = format!("{}: aucune trame capturée", spec.label);
            }
        }
        // Why each pipeline was skipped, so a fallback to a heavier one can be explained.
        if let Ok(mut log) = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(buf_dir.join("replay.log"))
        {
            use std::io::Write;
            let _ = writeln!(log, "{} {} ({}): {last_stderr_msg}", now_unix(), spec.label, if spec.has_audio { "audio" } else { "video" });
        }
        clear_buffer_ts(&buf_dir);
    }

    let final_err = if last_stderr_msg.is_empty() {
        "Impossible de démarrer le buffer Replay (aucun encodeur compatible)".to_string()
    } else {
        format!("Échec buffer Replay : {last_stderr_msg}")
    };

    let mut guard = state_mutex().lock().unwrap_or_else(|e| e.into_inner());
    guard.last_error = Some(final_err.clone());
    Err(final_err)
    }
}

/// Automatically deletes oldest UNPINNED captures when folder size exceeds max_storage_gb.
pub fn enforce_storage_limit(app: &AppHandle) {
    let max_gb = load_settings(app).capture.max_storage_gb;
    if max_gb == 0 {
        return;
    }
    let limit_bytes = (max_gb as u64) * 1024 * 1024 * 1024;
    let Ok(dir) = captures_dir(app) else {
        return;
    };
    let meta_map = load_meta_map(&dir);
    let Ok(entries) = fs::read_dir(&dir) else {
        return;
    };

    let mut files: Vec<(SystemTime, u64, bool, String, PathBuf)> = Vec::new();
    let mut total_bytes: u64 = 0;

    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        if !matches!(ext.as_str(), "mp4" | "mkv" | "png" | "jpg" | "jpeg" | "webp") {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let sz = meta.len();
        total_bytes = total_bytes.saturating_add(sz);
        let modified = meta.modified().unwrap_or(UNIX_EPOCH);
        let fname = entry.file_name().to_string_lossy().to_string();
        let pinned = meta_map.get(&fname).map(|m| m.pinned).unwrap_or(false);
        files.push((modified, sz, pinned, fname, p));
    }

    if total_bytes <= limit_bytes {
        return;
    }

    files.sort_by_key(|(t, _, _, _, _)| *t);
    for (_, sz, pinned, fname, path) in files {
        if total_bytes <= limit_bytes {
            break;
        }
        if pinned {
            continue;
        }
        if fs::remove_file(&path).is_ok() {
            total_bytes = total_bytes.saturating_sub(sz);
            remove_meta_entry(&dir, &fname);
        }
    }
}

/// `until` closes an automatic clip at the moment plus post-roll, rather than
/// at the time the background worker eventually writes it. Manual clips end now.
pub fn save_replay_clip_with_meta(
    app: &AppHandle,
    game_name: Option<String>,
    auto_captured: bool,
    trigger_label: Option<String>,
    until: Option<SystemTime>,
) -> Result<CaptureItem, String> {
    let status = get_replay_status(app);
    if !load_settings(app).capture.enabled {
        return Err("La capture est désactivée dans les paramètres".to_string());
    }
    if !status.active {
        return Err("Activez d'abord le Replay pour sauvegarder un clip".to_string());
    }

    let _lock = export_lock().lock().unwrap_or_else(|e| e.into_inner());
    let cap_cfg = load_settings(app).capture;
    #[cfg(target_os = "macos")]
    let audio_tracks = {
        let mut tracks = Vec::new();
        if status.audio_active {
            tracks.push("system".to_string());
        }
        if status.mic_active {
            tracks.push("microphone".to_string());
        }
        tracks
    };
    #[cfg(not(target_os = "macos"))]
    let audio_tracks: Vec<String> = Vec::new();
    let keep_segments = ((cap_cfg.replay_duration / SEGMENT_SECS).max(4)) as usize;
    let buf_dir = buffer_dir(app)?;
    let out_dir = captures_dir(app)?;

    let mut segments: Vec<(SystemTime, PathBuf)> = fs::read_dir(&buf_dir)
        .map_err(|e| format!("Lecture buffer impossible: {e}"))?
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("ts") {
                return None;
            }
            let meta = entry.metadata().ok()?;
            if meta.len() < 2048 {
                return None;
            }
            Some((meta.modified().unwrap_or(UNIX_EPOCH), path))
        })
        .collect();
    segments.sort_by_key(|(modified, _)| *modified);

    if let Some(end) = until {
        // Segment modification time approximates its last encoded frame. Keep
        // the segment containing the requested post-roll end, but exclude later data.
        let limit = end + Duration::from_secs(SEGMENT_SECS as u64);
        if segments.iter().any(|(modified, _)| *modified <= limit) {
            segments.retain(|(modified, _)| *modified <= limit);
        }
    }
    if segments.is_empty() {
        return Err("Buffer en cours d'initialisation, patientez 2 secondes".to_string());
    }

    let newest_in_progress = until.is_none()
        && segments
            .last()
            .and_then(|(modified, _)| modified.elapsed().ok())
            .is_some_and(|age| age < Duration::from_millis(700));
    let partial_secs = if newest_in_progress && segments.len() >= 2 {
        segments[segments.len() - 2]
            .0
            .elapsed()
            .map(|age| age.as_secs_f64())
            .unwrap_or(0.0)
            .min(SEGMENT_SECS as f64)
            - 0.3
    } else {
        0.0
    };
    if newest_in_progress && partial_secs < 0.5 && segments.len() >= 2 {
        segments.pop();
    }
    let partial = (newest_in_progress && partial_secs >= 0.5).then_some(partial_secs);

    let take = keep_segments + usize::from(partial.is_some());
    let start_idx = segments.len().saturating_sub(take);
    let chosen = &segments[start_idx..];
    let full_count = chosen.len() - usize::from(partial.is_some());
    let clip_span_secs = full_count as f64 * SEGMENT_SECS as f64 + partial.unwrap_or(0.0);
    let clip_end_sys = until
        .or_else(|| Some(SystemTime::now()))
        .unwrap_or_else(SystemTime::now);
    let clip_start_sys = clip_end_sys
        .checked_sub(Duration::from_secs_f64(clip_span_secs))
        .unwrap_or(UNIX_EPOCH);

    let ts = now_unix();
    let seq = FILE_SEQ.fetch_add(1, Ordering::Relaxed);
    let concat_path = buf_dir.join(format!("concat_{ts}_{seq}.txt"));
    let mut concat_body = String::new();
    for (_, seg_path) in chosen {
        let escaped = seg_path
            .to_string_lossy()
            .replace('\\', "/")
            .replace('\'', "'\\''");
        concat_body.push_str(&format!("file '{escaped}'\n"));
    }
    if let (Some(secs), Some((_, last))) = (partial, chosen.last()) {
        concat_body.push_str(&format!("outpoint {:.3}\n", probe_start_secs(last) + secs));
    }
    fs::write(&concat_path, concat_body)
        .map_err(|e| format!("Erreur création liste concat: {e}"))?;

    let prefix = if auto_captured { "autoclip" } else { "clip" };
    let filename = format!("{prefix}_{ts}_{seq}.mp4");
    let out_path = out_dir.join(&filename);

    let mut copy_command = Command::new("ffmpeg");
    copy_command
        .args([
            "-y", "-hide_banner", "-loglevel", "error", "-fflags", "+genpts+discardcorrupt",
            "-f", "concat", "-safe", "0", "-i",
        ])
        .arg(&concat_path)
        // Explicit maps are important: FFmpeg's automatic stream selection
        // otherwise keeps only one of the separate system/microphone tracks.
        .args(["-map", "0:v:0", "-map", "0:a?", "-c", "copy",
            "-avoid_negative_ts", "make_zero", "-movflags", "+faststart"]);
    for (track_index, source) in audio_tracks.iter().enumerate() {
        let title = if source == "system" { "Son de l'ordinateur" } else { "Microphone" };
        copy_command
            .arg(format!("-metadata:s:a:{track_index}"))
            .arg(format!("title={title}"))
            .arg(format!("-metadata:s:a:{track_index}"))
            .arg(format!("handler_name={title}"));
    }
    let mut result = copy_command
        .arg(&out_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .no_window()
        .status();

    // Kuro uses a lean stream-copy path. If this particular FFmpeg build
    // rejects MP4 muxing or timestamps, retry with portable H.264/AAC while
    // retaining every audio stream.
    let copied_ok = matches!(&result, Ok(status) if status.success())
        && fs::metadata(&out_path).map(|meta| meta.len() > 4096).unwrap_or(false);
    if !copied_ok {
        let _ = fs::remove_file(&out_path);
        let mut fallback_command = Command::new("ffmpeg");
        fallback_command
            .args([
                "-y", "-hide_banner", "-loglevel", "error", "-fflags", "+genpts+discardcorrupt",
                "-f", "concat", "-safe", "0", "-i",
            ])
            .arg(&concat_path)
            .args([
                "-map", "0:v:0", "-map", "0:a?",
                "-c:v", "libx264", "-preset", "veryfast", "-crf", "20",
                "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "160k",
                "-movflags", "+faststart",
            ]);
        for (track_index, source) in audio_tracks.iter().enumerate() {
            let title = if source == "system" { "Son de l'ordinateur" } else { "Microphone" };
            fallback_command
                .arg(format!("-metadata:s:a:{track_index}"))
                .arg(format!("title={title}"))
                .arg(format!("-metadata:s:a:{track_index}"))
                .arg(format!("handler_name={title}"));
        }
        result = fallback_command
            .arg(&out_path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .no_window()
            .status();
    }
    let _ = fs::remove_file(&concat_path);

    match result {
        Ok(status)
            if status.success()
                && fs::metadata(&out_path).map(|meta| meta.len() > 4096).unwrap_or(false) =>
        {
            let resolved_game = game_name.or_else(|| detect_active_game_name(app));
            let markers: Vec<ClipMarker> = {
                let guard = state_mutex().lock().unwrap_or_else(|e| e.into_inner());
                guard
                    .bookmarks
                    .iter()
                    .filter_map(|bookmark| {
                        let offset = bookmark
                            .recorded_at
                            .duration_since(clip_start_sys)
                            .ok()?
                            .as_secs_f64();
                        (offset >= 0.0 && offset <= clip_span_secs + 1.0).then(|| ClipMarker {
                            time_sec: offset.min(clip_span_secs.max(1.0)),
                            label: bookmark.label.clone(),
                            kind: bookmark.kind.clone(),
                        })
                    })
                    .collect()
            };

            let mut markers = markers;
            if auto_captured {
                markers.push(ClipMarker {
                    time_sec: (clip_span_secs - 2.5).max(1.0),
                    label: trigger_label.clone().unwrap_or_else(|| "Action".to_string()),
                    kind: "autoclip".to_string(),
                });
            }
            save_meta_entry(
                &out_dir,
                &filename,
                CaptureMetaEntry {
                    game_name: resolved_game.clone(),
                    auto_captured,
                    trigger_label: trigger_label.clone(),
                    pinned: false,
                    custom_title: None,
                    markers: markers.clone(),
                    audio_tracks: audio_tracks.clone(),
                },
            );
            enforce_storage_limit(app);
            record_engine_event(
                trigger_label
                    .as_ref()
                    .map(|label| format!("{label} · {}", resolved_game.as_deref().unwrap_or("Clip")))
                    .unwrap_or_else(|| {
                        format!("Clip sauvegardé · {}", resolved_game.as_deref().unwrap_or("Manuel"))
                    }),
            );
            MATCH_CLIPS.fetch_add(1, Ordering::Relaxed);
            if auto_captured {
                MATCH_AUTO_CLIPS.fetch_add(1, Ordering::Relaxed);
            }

            Ok(CaptureItem {
                id: filename.clone(),
                filename,
                path: out_path.to_string_lossy().to_string(),
                kind: "clip".to_string(),
                created_at: ts,
                size_bytes: fs::metadata(&out_path).map(|meta| meta.len()).unwrap_or(0),
                game_name: resolved_game,
                auto_captured,
                trigger_label,
                pinned: false,
                custom_title: None,
                markers,
                audio_tracks,
            })
        }
        _ => {
            let mut guard = state_mutex().lock().unwrap_or_else(|e| e.into_inner());
            guard.last_error = Some("Échec de l'exportation concat du clip".to_string());
            Err("Échec de l'exportation du clip".to_string())
        }
    }
}
pub fn save_replay_clip(app: &AppHandle) -> Result<CaptureItem, String> {
    save_replay_clip_with_meta(app, None, false, None, None)
}

pub fn trim_clip(
    app: &AppHandle,
    path: String,
    start_sec: f64,
    end_sec: f64,
) -> Result<CaptureItem, String> {
    if !is_ffmpeg_available() {
        return Err("FFmpeg introuvable dans le PATH système".to_string());
    }
    if end_sec <= start_sec || (end_sec - start_sec) < 0.4 {
        return Err("La durée de découpe doit être d'au moins 0,4 s".to_string());
    }

    let base = captures_dir(app)?;
    let src = PathBuf::from(&path);
    let canon_base = fs::canonicalize(&base).map_err(|e| format!("Erreur dossier: {e}"))?;
    let canon_src = fs::canonicalize(&src).map_err(|e| format!("Fichier introuvable: {e}"))?;

    if !canon_src.starts_with(&canon_base) {
        return Err("Chemin de clip invalide".to_string());
    }

    let src_name = src
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let prev_meta = load_meta_map(&base).get(&src_name).cloned();
    let audio_tracks = prev_meta
        .as_ref()
        .map(|meta| meta.audio_tracks.clone())
        .unwrap_or_default();

    let ts = now_unix();
    let seq = FILE_SEQ.fetch_add(1, Ordering::Relaxed);
    let filename = format!("clip_trim_{ts}_{seq}.mp4");
    let out_path = base.join(&filename);
    let start_str = format!("{start_sec:.3}");
    let end_str = format!("{end_sec:.3}");

    let status = Command::new("ffmpeg")
        .args([
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-ss",
            &start_str,
            "-to",
            &end_str,
            "-i",
        ])
        .arg(&canon_src)
        .args(["-map", "0:v:0", "-map", "0:a?", "-c", "copy", "-movflags", "+faststart"])
        .arg(&out_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .no_window()
        .status()
        .map_err(|e| format!("Erreur FFmpeg trim: {e}"))?;

    if !status.success() || !out_path.exists() {
        return Err("Échec de la découpe du clip".to_string());
    }

    let game_name = prev_meta.as_ref().and_then(|m| m.game_name.clone());
    let custom_title = prev_meta.as_ref().and_then(|m| m.custom_title.clone());
    let shifted_markers: Vec<ClipMarker> = prev_meta
        .as_ref()
        .map(|m| {
            m.markers
                .iter()
                .filter(|mk| mk.time_sec >= start_sec && mk.time_sec <= end_sec)
                .map(|mk| ClipMarker {
                    time_sec: (mk.time_sec - start_sec).max(0.0),
                    label: mk.label.clone(),
                    kind: mk.kind.clone(),
                })
                .collect()
        })
        .unwrap_or_default();

    save_meta_entry(
        &base,
        &filename,
        CaptureMetaEntry {
            game_name: game_name.clone(),
            auto_captured: false,
            trigger_label: Some("Découpé".to_string()),
            pinned: false,
            custom_title: custom_title.clone(),
            markers: shifted_markers.clone(),
            audio_tracks: audio_tracks.clone(),
        },
    );

    let size_bytes = fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);
    Ok(CaptureItem {
        id: filename.clone(),
        filename,
        path: out_path.to_string_lossy().to_string(),
        kind: "clip".to_string(),
        created_at: ts,
        size_bytes,
        game_name,
        auto_captured: false,
        trigger_label: Some("Découpé".to_string()),
        pinned: false,
        custom_title,
        markers: shifted_markers,
        audio_tracks,
    })
}

/// Exports a non-destructive copy of a Replay clip with independent per-track gain.
pub fn apply_clip_audio_volumes(
    app: &AppHandle,
    path: String,
    system_volume: f64,
    microphone_volume: f64,
) -> Result<CaptureItem, String> {
    if !is_ffmpeg_available() {
        return Err("FFmpeg introuvable dans le PATH système".to_string());
    }
    if !system_volume.is_finite()
        || !microphone_volume.is_finite()
        || !(0.0..=2.0).contains(&system_volume)
        || !(0.0..=2.0).contains(&microphone_volume)
    {
        return Err("Les volumes audio doivent être compris entre 0 et 200 %.".to_string());
    }

    let base = captures_dir(app)?;
    let src = PathBuf::from(&path);
    let canon_base = fs::canonicalize(&base).map_err(|e| format!("Erreur dossier: {e}"))?;
    let canon_src = fs::canonicalize(&src).map_err(|e| format!("Fichier introuvable: {e}"))?;
    if !canon_src.starts_with(&canon_base) {
        return Err("Chemin de clip invalide".to_string());
    }

    let src_name = src
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();
    let prev_meta = load_meta_map(&base).get(&src_name).cloned();
    let audio_tracks = prev_meta
        .as_ref()
        .map(|meta| meta.audio_tracks.clone())
        .unwrap_or_default();
    if audio_tracks.is_empty() {
        return Err(
            "Ce clip ne contient pas encore de pistes audio séparées. Cette fonction s'applique aux nouveaux Replays avec les pistes ordinateur et microphone indépendantes."
                .to_string(),
        );
    }
    if audio_tracks.len() > 2
        || audio_tracks
            .iter()
            .any(|track| track != "system" && track != "microphone")
    {
        return Err("La disposition des pistes audio de ce clip n'est pas prise en charge.".into());
    }

    let probe = Command::new("ffprobe")
        .args([
            "-v", "error", "-select_streams", "a",
            "-show_entries", "stream=index", "-of", "csv=p=0",
        ])
        .arg(&canon_src)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .no_window()
        .output()
        .map_err(|error| format!("Vérification des pistes audio impossible : {error}"))?;
    if !probe.status.success() {
        return Err("Impossible de lire les pistes audio de ce clip.".into());
    }
    let stream_count = String::from_utf8_lossy(&probe.stdout)
        .lines()
        .filter(|line| !line.trim().is_empty())
        .count();
    if stream_count < audio_tracks.len() {
        return Err(format!(
            "Le clip contient {stream_count} piste(s) audio, mais ses métadonnées en attendent {}. Le fichier ne sera pas modifié.",
            audio_tracks.len()
        ));
    }

    let ts = now_unix();
    let seq = FILE_SEQ.fetch_add(1, Ordering::Relaxed);
    let filename = format!("clip_audio_{ts}_{seq}.mp4");
    let out_path = base.join(&filename);
    let mut command = Command::new("ffmpeg");
    command
        .args(["-y", "-hide_banner", "-loglevel", "error", "-i"])
        .arg(&canon_src)
        .args([
            "-map", "0:v:0",
            "-c:v", "copy",
            "-map_metadata", "0",
            "-map_chapters", "0",
        ]);

    for (track_index, source) in audio_tracks.iter().enumerate() {
        let gain = match source.as_str() {
            "system" => system_volume,
            "microphone" => microphone_volume,
            _ => unreachable!("audio_tracks was validated above"),
        };
        let title = if source == "system" {
            "Son de l'ordinateur"
        } else {
            "Microphone"
        };
        command
            .arg("-map")
            .arg(format!("0:a:{track_index}"))
            .arg(format!("-filter:a:{track_index}"))
            .arg(format!("volume={gain:.3}"))
            .arg(format!("-metadata:s:a:{track_index}"))
            .arg(format!("title={title}"))
            .arg(format!("-metadata:s:a:{track_index}"))
            .arg(format!("handler_name={title}"));
    }

    let status = command
        .args(["-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart"])
        .arg(&out_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .no_window()
        .status()
        .map_err(|error| format!("Erreur FFmpeg pendant l'ajustement des volumes : {error}"))?;

    if !status.success() || !out_path.exists()
        || fs::metadata(&out_path).map(|meta| meta.len() <= 4096).unwrap_or(true)
    {
        let _ = fs::remove_file(&out_path);
        return Err("Échec de l'export avec les nouveaux volumes audio.".into());
    }

    let game_name = prev_meta.as_ref().and_then(|meta| meta.game_name.clone());
    let custom_title = prev_meta.as_ref().and_then(|meta| meta.custom_title.clone());
    let markers = prev_meta
        .as_ref()
        .map(|meta| meta.markers.clone())
        .unwrap_or_default();
    let auto_captured = prev_meta.as_ref().map(|meta| meta.auto_captured).unwrap_or(false);

    save_meta_entry(
        &base,
        &filename,
        CaptureMetaEntry {
            game_name: game_name.clone(),
            auto_captured,
            trigger_label: Some("Volumes audio ajustés".to_string()),
            pinned: false,
            custom_title: custom_title.clone(),
            markers: markers.clone(),
            audio_tracks: audio_tracks.clone(),
        },
    );
    enforce_storage_limit(app);

    Ok(CaptureItem {
        id: filename.clone(),
        filename,
        path: out_path.to_string_lossy().to_string(),
        kind: "clip".to_string(),
        created_at: ts,
        size_bytes: fs::metadata(&out_path).map(|meta| meta.len()).unwrap_or(0),
        game_name,
        auto_captured,
        trigger_label: Some("Volumes audio ajustés".to_string()),
        pinned: false,
        custom_title,
        markers,
        audio_tracks,
    })
}

/// Timestamp of a file's first packet (MPEG-TS segments start around 1.4s, not 0).
fn probe_start_secs(path: &Path) -> f64 {
    Command::new("ffprobe")
        .args(["-v", "error", "-show_entries", "format=start_time", "-of", "csv=p=0"])
        .arg(path)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .no_window()
        .output()
        .ok()
        .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<f64>().ok())
        .filter(|s| s.is_finite() && *s >= 0.0)
        .unwrap_or(1.4)
}

fn probe_duration_secs(path: &Path) -> f64 {
    let Ok(output) = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(path)
        .no_window()
        .output()
    else {
        return 30.0;
    };

    String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|d| *d > 1.0 && d.is_finite())
        .unwrap_or(30.0)
}

/// Extracts 120 normalized RMS audio amplitude bars (0.08..=1.0) via FFmpeg for the Segra Studio waveform.
pub fn get_clip_waveform(app: &AppHandle, path: String) -> Result<Vec<f32>, String> {
    const BARS: usize = 120;
    let base = captures_dir(app)?;
    let src = PathBuf::from(&path);
    let canon_base = fs::canonicalize(&base).map_err(|e| format!("Erreur dossier: {e}"))?;
    let canon_src = fs::canonicalize(&src).map_err(|e| format!("Fichier introuvable: {e}"))?;
    if !canon_src.starts_with(&canon_base) {
        return Err("Chemin de clip invalide".to_string());
    }

    let Ok(output) = Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-i"])
        .arg(&canon_src)
        .args(["-vn", "-ac", "1", "-ar", "200", "-f", "s16le", "-"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .no_window()
        .output()
    else {
        return Ok(vec![0.12; BARS]);
    };

    let bytes = output.stdout;
    if !output.status.success() || bytes.len() < 4 {
        return Ok(vec![0.12; BARS]);
    }

    let sample_count = bytes.len() / 2;
    let mut samples = Vec::with_capacity(sample_count);
    for chunk in bytes.chunks_exact(2) {
        samples.push(i16::from_le_bytes([chunk[0], chunk[1]]) as f32 / 32768.0);
    }

    let bucket_size = (samples.len() / BARS).max(1);
    let mut peaks = Vec::with_capacity(BARS);
    for i in 0..BARS {
        let start = i * bucket_size;
        if start >= samples.len() {
            peaks.push(0.08);
            continue;
        }
        let end = ((i + 1) * bucket_size).min(samples.len());
        let sum_sq: f32 = samples[start..end].iter().map(|s| s * s).sum();
        let rms = (sum_sq / ((end - start).max(1) as f32)).sqrt();
        peaks.push(rms);
    }

    let max_peak = peaks.iter().copied().fold(0.001_f32, f32::max);
    Ok(peaks
        .into_iter()
        .map(|p| (0.1 + 0.9 * (p / max_peak)).clamp(0.08, 1.0))
        .collect())
}

/// Captures a high-res PNG frame directly from an exact timestamp inside any video clip.
pub fn capture_clip_frame(
    app: &AppHandle,
    path: String,
    time_sec: f64,
) -> Result<CaptureItem, String> {
    if !is_ffmpeg_available() {
        return Err("FFmpeg introuvable dans le PATH système".to_string());
    }

    let base = captures_dir(app)?;
    let src = PathBuf::from(&path);
    let canon_base = fs::canonicalize(&base).map_err(|e| format!("Erreur dossier: {e}"))?;
    let canon_src = fs::canonicalize(&src).map_err(|e| format!("Fichier introuvable: {e}"))?;
    if !canon_src.starts_with(&canon_base) {
        return Err("Chemin de clip invalide".to_string());
    }

    let src_name = src
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let prev_meta = load_meta_map(&base).get(&src_name).cloned();

    let ts = now_unix();
    let seq = FILE_SEQ.fetch_add(1, Ordering::Relaxed);
    let filename = format!("frame_{ts}_{seq}.png");
    let out_path = base.join(&filename);
    let t_str = format!("{:.3}", time_sec.max(0.0));

    let status = Command::new("ffmpeg")
        .args(["-y", "-hide_banner", "-loglevel", "error", "-ss", &t_str, "-i"])
        .arg(&canon_src)
        .args(["-frames:v", "1"])
        .arg(&out_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .no_window()
        .status()
        .map_err(|e| format!("Erreur extraction image: {e}"))?;

    if !status.success() || !out_path.exists() {
        return Err("Échec d'extraction de l'image".to_string());
    }

    let game_name = prev_meta.as_ref().and_then(|m| m.game_name.clone());
    save_meta_entry(
        &base,
        &filename,
        CaptureMetaEntry {
            game_name: game_name.clone(),
            auto_captured: false,
            trigger_label: Some("Image du clip".to_string()),
            pinned: false,
            custom_title: None,
            markers: Vec::new(),
            audio_tracks: Vec::new(),
        },
    );

    overlay::show_overlay_notification(
        app,
        "screenshot",
        "Image extraite du clip".to_string(),
        game_name.clone().unwrap_or_else(|| filename.clone()),
    );

    let size_bytes = fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);
    Ok(CaptureItem {
        id: filename.clone(),
        filename,
        path: out_path.to_string_lossy().to_string(),
        kind: "screenshot".to_string(),
        created_at: ts,
        size_bytes,
        game_name,
        auto_captured: false,
        trigger_label: Some("Image du clip".to_string()),
        pinned: false,
        custom_title: None,
        markers: Vec::new(),
        audio_tracks: Vec::new(),
    })
}

/// Re-encodes any clip to strictly fit under Discord's 10 MB free upload limit (~8.8 MB target).
pub fn compress_for_discord(app: &AppHandle, path: String) -> Result<CaptureItem, String> {
    if !is_ffmpeg_available() {
        return Err("FFmpeg introuvable dans le PATH système".to_string());
    }

    let base = captures_dir(app)?;
    let src = PathBuf::from(&path);
    let canon_base = fs::canonicalize(&base).map_err(|e| format!("Erreur dossier: {e}"))?;
    let canon_src = fs::canonicalize(&src).map_err(|e| format!("Fichier introuvable: {e}"))?;
    if !canon_src.starts_with(&canon_base) {
        return Err("Chemin de clip invalide".to_string());
    }

    let src_name = src
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let prev_meta = load_meta_map(&base).get(&src_name).cloned();
    let audio_tracks = prev_meta
        .as_ref()
        .map(|meta| meta.audio_tracks.clone())
        .unwrap_or_default();

    let duration = probe_duration_secs(&canon_src).max(2.0);
    let total_kbps = (8.8 * 8.0 * 1024.0) / duration;
    let video_kbps = (total_kbps - 96.0).clamp(250.0, 4500.0).round() as u32;
    let vrate = format!("{video_kbps}k");
    let maxrate = format!("{}k", (video_kbps * 12) / 10);
    let bufsize = format!("{}k", video_kbps * 2);

    let ts = now_unix();
    let seq = FILE_SEQ.fetch_add(1, Ordering::Relaxed);
    let filename = format!("discord_{ts}_{seq}.mp4");
    let out_path = base.join(&filename);

    let scale = if duration > 45.0 {
        "scale=-2:720"
    } else {
        "scale=-2:1080"
    };

    let mut encoded = false;
    for (codec, preset) in [("h264_nvenc", "p4"), ("libx264", "veryfast")] {
        let status = Command::new("ffmpeg")
            .args(["-y", "-hide_banner", "-loglevel", "error", "-i"])
            .arg(&canon_src)
            .args([
                "-map", "0:v:0", "-map", "0:a?",
                "-vf",
                scale,
                "-c:v",
                codec,
                "-preset",
                preset,
                "-b:v",
                &vrate,
                "-maxrate",
                &maxrate,
                "-bufsize",
                &bufsize,
                "-c:a",
                "aac",
                "-b:a",
                if audio_tracks.len() > 1 { "48k" } else { "96k" },
                "-movflags",
                "+faststart",
            ])
            .arg(&out_path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .no_window()
            .status();

        if matches!(status, Ok(s) if s.success()) && out_path.exists() {
            encoded = true;
            break;
        }
        let _ = fs::remove_file(&out_path);
    }

    if !encoded {
        return Err("Impossible de compresser le clip pour Discord".to_string());
    }

    let game_name = prev_meta.as_ref().and_then(|m| m.game_name.clone());
    let custom_title = prev_meta.as_ref().and_then(|m| m.custom_title.clone());
    let markers = prev_meta
        .as_ref()
        .map(|m| m.markers.clone())
        .unwrap_or_default();

    save_meta_entry(
        &base,
        &filename,
        CaptureMetaEntry {
            game_name: game_name.clone(),
            auto_captured: false,
            trigger_label: Some("Discord <10Mo".to_string()),
            pinned: false,
            custom_title: custom_title.clone(),
            markers: markers.clone(),
            audio_tracks: prev_meta
                .as_ref()
                .map(|meta| meta.audio_tracks.clone())
                .unwrap_or_default(),
        },
    );

    let size_bytes = fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);
    Ok(CaptureItem {
        id: filename.clone(),
        filename,
        path: out_path.to_string_lossy().to_string(),
        kind: "clip".to_string(),
        created_at: ts,
        size_bytes,
        game_name,
        auto_captured: false,
        trigger_label: Some("Discord <10Mo".to_string()),
        pinned: false,
        custom_title,
        markers,
        audio_tracks,
    })
}

/// Builds a pure RFC-7578 multipart/form-data body without needing extra reqwest cargo features.
pub fn build_multipart_form(
    boundary: &str,
    fields: &[(&str, &str)],
    file_field: &str,
    filename: &str,
    content_type: &str,
    file_bytes: &[u8],
) -> Vec<u8> {
    let mut body = Vec::with_capacity(file_bytes.len() + 512);
    for (k, v) in fields {
        body.extend_from_slice(
            format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n")
                .as_bytes(),
        );
    }
    let clean_name = filename.replace('"', "_");
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"{file_field}\"; filename=\"{clean_name}\"\r\nContent-Type: {content_type}\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(file_bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

#[cfg(target_os = "windows")]
fn copy_text_to_clipboard(text: &str) {
    let _ = Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-STA",
            "-Command",
            "Set-Clipboard -Value $env:SHARE_URL",
        ])
        .env("SHARE_URL", text)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .no_window()
        .status();
}

#[cfg(target_os = "macos")]
fn copy_text_to_clipboard(text: &str) {
    if let Ok(mut child) = Command::new("pbcopy")
        .stdin(Stdio::piped())
        .spawn()
    {
        if let Some(mut stdin) = child.stdin.take() {
            use std::io::Write;
            let _ = stdin.write_all(text.as_bytes());
        }
        let _ = child.wait();
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn copy_text_to_clipboard(text: &str) {
    for (bin, args) in [("wl-copy", &[][..]), ("xclip", &["-selection", "clipboard"][..])] {
        if let Ok(mut child) = Command::new(bin).args(args).stdin(Stdio::piped()).spawn() {
            if let Some(mut stdin) = child.stdin.take() {
                use std::io::Write;
                let _ = stdin.write_all(text.as_bytes());
            }
            if matches!(child.wait(), Ok(s) if s.success()) {
                return;
            }
        }
    }
}

/// Uploads a clip or screenshot to an expiring direct-MP4 host (litterbox.catbox.moe primary, uguu.se fallback)
/// so the copied URL embeds an inline playable video player in Discord & browsers (like YouTube).
pub async fn share_clip_link(
    app: &AppHandle,
    path: String,
    expire_minutes: u32,
) -> Result<ShareLinkResult, String> {
    let base = captures_dir(app)?;
    let target = PathBuf::from(&path);
    let canon_base = fs::canonicalize(&base).map_err(|e| format!("Erreur dossier: {e}"))?;
    let canon_target = fs::canonicalize(&target).map_err(|e| format!("Fichier introuvable: {e}"))?;
    if !canon_target.starts_with(&canon_base) {
        return Err("Chemin de capture invalide".to_string());
    }

    let bytes = fs::read(&canon_target).map_err(|e| format!("Lecture impossible: {e}"))?;
    let filename = canon_target
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "clip.mp4".to_string());
    let mime = if filename.to_ascii_lowercase().ends_with(".png") {
        "image/png"
    } else {
        "video/mp4"
    };

    let mins = expire_minutes.clamp(60, 4320);
    let (litter_time, effective_mins) = if mins <= 60 {
        ("1h", 60)
    } else if mins <= 720 {
        ("12h", 720)
    } else if mins <= 1440 {
        ("24h", 1440)
    } else {
        ("72h", 4320)
    };

    let mut builder = reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .user_agent("SteamLauncherClipStudio/1.0");
    if let Ok(ca_path) = std::env::var("SSL_CERT_FILE") {
        if let Ok(pem) = fs::read(ca_path) {
            if let Ok(cert) = reqwest::Certificate::from_pem(&pem) {
                builder = builder.add_root_certificate(cert);
            }
        }
    }
    let client = builder
        .build()
        .map_err(|e| format!("Client HTTP invalide: {e}"))?;

    let boundary = format!(
        "----SteamLauncherBoundary{:x}{}",
        now_unix(),
        FILE_SEQ.fetch_add(1, Ordering::Relaxed)
    );

    // 1. Primary: litterbox.catbox.moe -> returns direct video/mp4 URL (inline player in Discord & browsers)
    let litter_body = build_multipart_form(
        &boundary,
        &[("reqtype", "fileupload"), ("time", litter_time)],
        "fileToUpload",
        &filename,
        mime,
        &bytes,
    );
    if let Ok(resp) = client
        .post("https://litterbox.catbox.moe/resources/internals/api.php")
        .header(
            "Content-Type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(litter_body)
        .send()
        .await
    {
        if resp.status().is_success() {
            if let Ok(txt) = resp.text().await {
                let url = txt.trim().to_string();
                if url.starts_with("http") {
                    let res = ShareLinkResult {
                        url: url.clone(),
                        direct_url: url,
                        provider: "litterbox.catbox.moe".to_string(),
                        expire_minutes: effective_mins,
                        expires_at: now_unix().saturating_add((effective_mins as u64) * 60),
                    };
                    copy_text_to_clipboard(&res.url);
                    overlay::show_overlay_notification(
                        app,
                        "share",
                        format!("Lien vidéo copié ({litter_time})"),
                        res.url.clone(),
                    );
                    return Ok(res);
                }
            }
        }
    }

    // 2. Fallback: uguu.se -> direct .mp4 link (expires in 3h)
    let uguu_body = build_multipart_form(
        &boundary,
        &[],
        "files[]",
        &filename,
        mime,
        &bytes,
    );
    let resp = client
        .post("https://uguu.se/upload")
        .header(
            "Content-Type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(uguu_body)
        .send()
        .await
        .map_err(|e| format!("Échec envoi lien vidéo: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Serveur de partage HTTP {}", resp.status()));
    }
    let json: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("Réponse partage invalide: {e}"))?;
    let url = json
        .get("files")
        .and_then(|f| f.get(0))
        .and_then(|first| first.get("url"))
        .and_then(|u| u.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| s.starts_with("http"))
        .ok_or_else(|| "URL vidéo directe introuvable dans la réponse".to_string())?;

    let res = ShareLinkResult {
        url: url.clone(),
        direct_url: url,
        provider: "uguu.se".to_string(),
        expire_minutes: 180,
        expires_at: now_unix().saturating_add(180 * 60),
    };
    copy_text_to_clipboard(&res.url);
    overlay::show_overlay_notification(
        app,
        "share",
        "Lien vidéo copié (3h)".to_string(),
        res.url.clone(),
    );
    Ok(res)
}

pub async fn send_capture_to_discord_webhook(app: &AppHandle, path: String) -> Result<String, String> {
    let settings = load_settings(app);
    let webhook = settings.discord_webhook_url.trim().to_string();
    if !(webhook.starts_with("https://discord.com/api/webhooks/")
        || webhook.starts_with("https://discordapp.com/api/webhooks/"))
    {
        return Err(
            "Configurez d'abord une URL Webhook Discord valide dans Paramètres → Système"
                .to_string(),
        );
    }

    let base = captures_dir(app)?;
    let target = PathBuf::from(&path);
    let canon_base = fs::canonicalize(&base).map_err(|e| format!("Erreur dossier: {e}"))?;
    let canon_target = fs::canonicalize(&target).map_err(|e| format!("Fichier introuvable: {e}"))?;
    if !canon_target.starts_with(&canon_base) {
        return Err("Chemin de capture invalide".to_string());
    }

    let filename = canon_target
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "capture.mp4".to_string());
    let is_png = filename.to_ascii_lowercase().ends_with(".png");
    let mime = if is_png { "image/png" } else { "video/mp4" };

    let meta_map = load_meta_map(&base);
    let meta_entry = meta_map.get(&filename);

    let orig_size = fs::metadata(&canon_target).map(|m| m.len()).unwrap_or(0);
    let mut temp_file: Option<PathBuf> = None;

    let upload_bytes = if !is_png && orig_size > 9_600_000 && is_ffmpeg_available() {
        let duration = probe_duration_secs(&canon_target).max(2.0);
        let total_kbps = (8.8 * 8.0 * 1024.0) / duration;
        let video_kbps = (total_kbps - 96.0).clamp(250.0, 4500.0).round() as u32;
        let vrate = format!("{video_kbps}k");
        let maxrate = format!("{}k", (video_kbps * 12) / 10);
        let bufsize = format!("{}k", video_kbps * 2);
        let scale = if duration > 45.0 {
            "scale=-2:720"
        } else {
            "scale=-2:1080"
        };

        let tmp = std::env::temp_dir().join(format!(
            "sl_discord_{}_{}.mp4",
            now_unix(),
            FILE_SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        let mut encoded = false;
        for (codec, preset) in [("h264_nvenc", "p4"), ("libx264", "veryfast")] {
            let status = Command::new("ffmpeg")
                .args(["-y", "-hide_banner", "-loglevel", "error", "-i"])
                .arg(&canon_target)
                .args([
                    "-vf",
                    scale,
                    "-c:v",
                    codec,
                    "-preset",
                    preset,
                    "-b:v",
                    &vrate,
                    "-maxrate",
                    &maxrate,
                    "-bufsize",
                    &bufsize,
                    "-c:a",
                    "aac",
                    "-b:a",
                    "96k",
                    "-movflags",
                    "+faststart",
                ])
                .arg(&tmp)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .no_window()
                .status();
            if matches!(status, Ok(s) if s.success()) && tmp.exists() {
                encoded = true;
                break;
            }
            let _ = fs::remove_file(&tmp);
        }

        if encoded {
            temp_file = Some(tmp.clone());
            fs::read(&tmp).map_err(|e| format!("Lecture temporaire impossible: {e}"))?
        } else {
            fs::read(&canon_target).map_err(|e| format!("Lecture impossible: {e}"))?
        }
    } else {
        fs::read(&canon_target).map_err(|e| format!("Lecture impossible: {e}"))?
    };

    if let Some(tmp) = temp_file {
        let _ = fs::remove_file(tmp);
    }

    if upload_bytes.len() > 24 * 1024 * 1024 {
        return Err("Fichier trop volumineux pour le Webhook Discord".to_string());
    }

    let content_text = match (
        meta_entry.and_then(|m| m.custom_title.as_deref()),
        meta_entry.and_then(|m| m.game_name.as_deref()),
        meta_entry.and_then(|m| m.trigger_label.as_deref()),
    ) {
        (Some(title), Some(game), _) => format!("**{title}** · {game}"),
        (_, Some(game), Some(trig)) => format!("**{game}** · {trig}"),
        (_, Some(game), None) => format!("**{game}**"),
        (Some(title), None, _) => format!("**{title}**"),
        _ => "Capture partagée".to_string(),
    };

    let payload_json = serde_json::json!({ "content": content_text }).to_string();
    let boundary = format!(
        "----SteamLauncherDiscord{:x}{}",
        now_unix(),
        FILE_SEQ.fetch_add(1, Ordering::Relaxed)
    );
    let body = build_multipart_form(
        &boundary,
        &[("payload_json", &payload_json)],
        "files[0]",
        &filename,
        mime,
        &upload_bytes,
    );

    let mut builder = reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .user_agent("SteamLauncherWebhook/1.0");
    if let Ok(ca_path) = std::env::var("SSL_CERT_FILE") {
        if let Ok(pem) = fs::read(ca_path) {
            if let Ok(cert) = reqwest::Certificate::from_pem(&pem) {
                builder = builder.add_root_certificate(cert);
            }
        }
    }
    let client = builder
        .build()
        .map_err(|e| format!("Client HTTP invalide: {e}"))?;

    let resp = client
        .post(&webhook)
        .header(
            "Content-Type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(body)
        .send()
        .await
        .map_err(|e| format!("Échec envoi Discord: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Webhook Discord HTTP {}", resp.status()));
    }

    overlay::show_overlay_notification(
        app,
        "share",
        "Envoyé sur Discord".to_string(),
        meta_entry
            .and_then(|m| m.game_name.clone())
            .unwrap_or(filename),
    );
    Ok("Envoyé sur Discord".to_string())
}

/// Copies the actual video/image file onto the Windows file-drop clipboard (direct Ctrl+V in Discord).
pub fn copy_capture_to_clipboard(app: &AppHandle, path: String) -> Result<(), String> {
    let base = captures_dir(app)?;
    let target = PathBuf::from(&path);
    let canon_base = fs::canonicalize(&base).map_err(|e| format!("Erreur dossier: {e}"))?;
    let canon_target = fs::canonicalize(&target).map_err(|e| format!("Fichier introuvable: {e}"))?;
    if !canon_target.starts_with(&canon_base) {
        return Err("Chemin de capture invalide".to_string());
    }

    let raw = canon_target.to_string_lossy().to_string();
    let clean_path = raw.strip_prefix(r"\\?\").unwrap_or(&raw).to_string();

    #[cfg(target_os = "windows")]
    {
        let status = Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-STA",
                "-Command",
                "Add-Type -AssemblyName System.Windows.Forms; $col = New-Object System.Collections.Specialized.StringCollection; [void]$col.Add($env:CLIP_FILE_PATH); [System.Windows.Forms.Clipboard]::SetFileDropList($col)",
            ])
            .env("CLIP_FILE_PATH", &clean_path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .no_window()
            .status()
            .map_err(|e| format!("Erreur presse-papiers: {e}"))?;

        if !status.success() {
            return Err("Impossible de copier le fichier dans le presse-papiers".to_string());
        }
        Ok(())
    }

    #[cfg(not(target_os = "windows"))]
    {
        copy_text_to_clipboard(&clean_path);
        Ok(())
    }
}

pub fn toggle_pin_capture(app: &AppHandle, filename: String) -> Result<bool, String> {
    let dir = captures_dir(app)?;
    let mut map = load_meta_map(&dir);
    let entry = map.entry(filename).or_default();
    entry.pinned = !entry.pinned;
    let next = entry.pinned;
    save_meta_map(&dir, &map);
    Ok(next)
}

pub fn rename_capture(
    app: &AppHandle,
    filename: String,
    title: String,
) -> Result<Option<String>, String> {
    let dir = captures_dir(app)?;
    let mut map = load_meta_map(&dir);
    let entry = map.entry(filename).or_default();
    let clean = title.trim().to_string();
    entry.custom_title = if clean.is_empty() { None } else { Some(clean) };
    let out = entry.custom_title.clone();
    save_meta_map(&dir, &map);
    Ok(out)
}

pub fn take_screenshot(app: &AppHandle) -> Result<CaptureItem, String> {
    if !load_settings(app).capture.enabled {
        return Err("La capture est désactivée dans les paramètres".to_string());
    }
    // macOS and Linux use native screenshot tools; Linux falls back to ffmpeg on its own
    if cfg!(target_os = "windows") && !is_ffmpeg_available() {
        return Err("FFmpeg introuvable dans le PATH système".to_string());
    }

    let cap_cfg = load_settings(app).capture;
    let draw_mouse = if cap_cfg.include_cursor { "1" } else { "0" };

    let out_dir = captures_dir(app)?;
    let ts = now_unix();
    let seq = FILE_SEQ.fetch_add(1, Ordering::Relaxed);
    let filename = format!("screen_{ts}_{seq}.png");
    let out_path = out_dir.join(&filename);

    #[cfg(target_os = "windows")]
    {
        let status = Command::new("ffmpeg")
            .args([
                "-y",
                "-hide_banner",
                "-loglevel",
                "error",
                "-f",
                "gdigrab",
                "-framerate",
                "1",
                "-draw_mouse",
                draw_mouse,
                "-i",
                "desktop",
                "-frames:v",
                "1",
            ])
            .arg(&out_path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .no_window()
            .status()
            .map_err(|e| format!("Erreur FFmpeg screenshot: {e}"))?;

        if !status.success() || !out_path.exists() {
            return Err("Échec de la capture d'écran".to_string());
        }
    }

    #[cfg(target_os = "macos")]
    {
        let _ = draw_mouse;
        let mut args = vec!["-x"];
        if cap_cfg.include_cursor {
            args.push("-C");
        }
        let status = Command::new("screencapture")
            .args(&args)
            .arg(&out_path)
            .status()
            .map_err(|e| format!("screencapture error: {e}"))?;
        if !status.success() || !out_path.exists() {
            return Err("Échec de la capture d'écran".to_string());
        }
    }

    #[cfg(target_os = "linux")]
    {
        let mut ok = false;
        let cursor = cap_cfg.include_cursor;
        let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
        let tools: Vec<(&str, Vec<std::ffi::OsString>)> = {
            let p = out_path.as_os_str().to_owned();
            let mut v: Vec<(&str, Vec<std::ffi::OsString>)> = Vec::new();
            if wayland {
                let mut g: Vec<std::ffi::OsString> = Vec::new();
                if cursor {
                    g.push("-c".into());
                }
                g.push(p.clone());
                v.push(("grim", g));
            }
            v.push(("spectacle", vec!["-b".into(), "-n".into(), "-f".into(), "-o".into(), p.clone()]));
            v.push(("gnome-screenshot", {
                let mut g: Vec<std::ffi::OsString> = Vec::new();
                if cursor {
                    g.push("-p".into());
                }
                g.push("-f".into());
                g.push(p.clone());
                g
            }));
            v
        };
        for (bin, args) in tools {
            let status = Command::new(bin)
                .args(&args)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            if matches!(status, Ok(s) if s.success()) && out_path.exists() {
                ok = true;
                break;
            }
        }
        if !ok {
            let mut args: Vec<String> = vec!["-y".into(), "-hide_banner".into(), "-loglevel".into(), "error".into()];
            args.extend(video_input_args("1", draw_mouse));
            args.extend(["-frames:v".into(), "1".into()]);
            let status = Command::new("ffmpeg")
                .args(&args)
                .arg(&out_path)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map_err(|e| format!("Erreur FFmpeg screenshot: {e}"))?;
            ok = status.success() && out_path.exists();
        }
        if !ok {
            return Err("Échec de la capture d'écran".to_string());
        }
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        let _ = draw_mouse;
        return Err("Capture d'écran non supportée sur cette plateforme".to_string());
    }

    let game_name = detect_active_game_name(app);
    if game_name.is_some() {
        save_meta_entry(
            &out_dir,
            &filename,
            CaptureMetaEntry {
                game_name: game_name.clone(),
                auto_captured: false,
                trigger_label: None,
                pinned: false,
                custom_title: None,
                markers: Vec::new(),
                audio_tracks: Vec::new(),
            },
        );
    }
    enforce_storage_limit(app);

    let size_bytes = fs::metadata(&out_path).map(|m| m.len()).unwrap_or(0);
    Ok(CaptureItem {
        id: filename.clone(),
        filename,
        path: out_path.to_string_lossy().to_string(),
        kind: "screenshot".to_string(),
        created_at: ts,
        size_bytes,
        game_name,
        auto_captured: false,
        trigger_label: None,
        pinned: false,
        custom_title: None,
        markers: Vec::new(),
        audio_tracks: Vec::new(),
    })
}

pub fn list_captures(app: &AppHandle) -> Vec<CaptureItem> {
    let Ok(dir) = captures_dir(app) else {
        return Vec::new();
    };
    let meta_map = load_meta_map(&dir);
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };

    let mut items = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();

        let kind = match ext.as_str() {
            "png" | "jpg" | "jpeg" | "webp" => "screenshot",
            "mp4" | "mkv" => "clip",
            _ => continue,
        };

        let meta = match entry.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        let created_at = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let filename = entry.file_name().to_string_lossy().to_string();
        let cap_meta = meta_map.get(&filename);

        items.push(CaptureItem {
            id: filename.clone(),
            filename,
            path: path.to_string_lossy().to_string(),
            kind: kind.to_string(),
            created_at,
            size_bytes: meta.len(),
            game_name: cap_meta.and_then(|m| m.game_name.clone()),
            auto_captured: cap_meta.map(|m| m.auto_captured).unwrap_or(false),
            trigger_label: cap_meta.and_then(|m| m.trigger_label.clone()),
            pinned: cap_meta.map(|m| m.pinned).unwrap_or(false),
            custom_title: cap_meta.and_then(|m| m.custom_title.clone()),
            markers: cap_meta.map(|m| m.markers.clone()).unwrap_or_default(),
            audio_tracks: cap_meta.map(|m| m.audio_tracks.clone()).unwrap_or_default(),
        });
    }

    items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    items
}

pub fn delete_capture(app: &AppHandle, path: String) -> Result<(), String> {
    let base = captures_dir(app)?;
    let target = PathBuf::from(&path);
    let canon_base = fs::canonicalize(&base).map_err(|e| format!("Erreur dossier: {e}"))?;
    let canon_target = fs::canonicalize(&target).map_err(|e| format!("Fichier introuvable: {e}"))?;

    if !canon_target.starts_with(&canon_base) {
        return Err("Chemin de capture invalide".to_string());
    }
    let fname = canon_target
        .file_name()
        .map(|s| s.to_string_lossy().to_string());
    fs::remove_file(canon_target).map_err(|e| format!("Suppression impossible: {e}"))?;
    if let Some(f) = fname {
        remove_meta_entry(&base, &f);
    }
    Ok(())
}

pub fn open_captures_folder(app: &AppHandle) -> Result<(), String> {
    let dir = captures_dir(app)?;
    crate::platform::open_folder(&dir)
}

pub fn sync_global_shortcuts(app: &AppHandle, settings: &CaptureSettings) -> Result<(), String> {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    if !settings.enabled {
        let mut reg = hotkey_mutex().lock().unwrap_or_else(|e| e.into_inner());
        reg.clip_shortcut = None;
        reg.screenshot_shortcut = None;
        reg.bookmark_shortcut = None;
        return Ok(());
    }

    let clip_str = settings.clip_hotkey.trim();
    let screen_str = settings.screenshot_hotkey.trim();
    let bm_str = settings.bookmark_hotkey.trim();

    if !clip_str.is_empty() && clip_str.eq_ignore_ascii_case(screen_str) {
        return Err("Les raccourcis Clip et Screenshot doivent être différents".to_string());
    }
    if !bm_str.is_empty()
        && (bm_str.eq_ignore_ascii_case(clip_str) || bm_str.eq_ignore_ascii_case(screen_str))
    {
        return Err("Le raccourci Marqueur doit être différent de Clip et Screenshot".to_string());
    }

    let register_opt = |raw: &str, label: &str| -> Result<Option<Shortcut>, String> {
        if raw.is_empty() {
            return Ok(None);
        }
        let sc = Shortcut::from_str(raw)
            .map_err(|_| format!("Raccourci {label} invalide: {raw}"))?;
        gs.register(sc)
            .map_err(|e| format!("Impossible d'enregistrer {raw}: {e}"))?;
        Ok(Some(sc))
    };

    let clip_shortcut = register_opt(clip_str, "Clip")?;
    let screenshot_shortcut = match register_opt(screen_str, "Screenshot") {
        Ok(v) => v,
        Err(e) => {
            let _ = gs.unregister_all();
            return Err(e);
        }
    };
    let bookmark_shortcut = match register_opt(bm_str, "Marqueur") {
        Ok(v) => v,
        Err(e) => {
            let _ = gs.unregister_all();
            return Err(e);
        }
    };

    let mut reg = hotkey_mutex().lock().unwrap_or_else(|e| e.into_inner());
    reg.clip_shortcut = clip_shortcut;
    reg.screenshot_shortcut = screenshot_shortcut;
    reg.bookmark_shortcut = bookmark_shortcut;
    Ok(())
}

pub fn handle_global_shortcut(app: &AppHandle, shortcut: &Shortcut) {
    if !load_settings(app).capture.enabled {
        return;
    }
    let (is_clip, is_screen, is_bookmark) = {
        let reg = hotkey_mutex().lock().unwrap_or_else(|e| e.into_inner());
        (
            reg.clip_shortcut.as_ref() == Some(shortcut),
            reg.screenshot_shortcut.as_ref() == Some(shortcut),
            reg.bookmark_shortcut.as_ref() == Some(shortcut),
        )
    };

    if !is_clip && !is_screen && !is_bookmark {
        return;
    }

    let app_handle = app.clone();
    std::thread::spawn(move || {
        let sound = load_settings(&app_handle).capture.sound_feedback;
        if is_bookmark {
            add_timeline_bookmark(&app_handle, Some("Marqueur F10".to_string()), "bookmark");
            let _ = app_handle.emit(
                "capture-notice",
                CaptureNoticePayload {
                    message: "Marqueur posé sur le replay".to_string(),
                    kind: "screenshot".to_string(),
                    play_sound: sound,
                },
            );
        } else if is_clip {
            match save_replay_clip(&app_handle) {
                Ok(item) => {
                    overlay::show_overlay_notification(
                        &app_handle,
                        "clip",
                        "Clip sauvegardé".to_string(),
                        item.game_name
                            .clone()
                            .unwrap_or_else(|| item.filename.clone()),
                    );
                    let _ = app_handle.emit("capture-created", item);
                    let _ = app_handle.emit(
                        "capture-notice",
                        CaptureNoticePayload {
                            message: "Clip sauvegardé".to_string(),
                            kind: "clip".to_string(),
                            play_sound: sound,
                        },
                    );
                }
                Err(err) => {
                    let _ = app_handle.emit(
                        "capture-notice",
                        CaptureNoticePayload {
                            message: err,
                            kind: "error".to_string(),
                            play_sound: false,
                        },
                    );
                }
            }
        } else if is_screen {
            match take_screenshot(&app_handle) {
                Ok(item) => {
                    overlay::show_overlay_notification(
                        &app_handle,
                        "screenshot",
                        "Screenshot enregistré".to_string(),
                        item.game_name
                            .clone()
                            .unwrap_or_else(|| item.filename.clone()),
                    );
                    let _ = app_handle.emit("capture-created", item);
                    let _ = app_handle.emit(
                        "capture-notice",
                        CaptureNoticePayload {
                            message: "Screenshot enregistré".to_string(),
                            kind: "screenshot".to_string(),
                            play_sound: sound,
                        },
                    );
                }
                Err(err) => {
                    let _ = app_handle.emit(
                        "capture-notice",
                        CaptureNoticePayload {
                            message: err,
                            kind: "error".to_string(),
                            play_sound: false,
                        },
                    );
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_multipart_form_format() {
        let body = build_multipart_form(
            "TESTBOUNDARY",
            &[("expire", "600")],
            "file",
            "ace_clip.mp4",
            "video/mp4",
            b"FAKE_MP4",
        );
        let text = String::from_utf8_lossy(&body);
        assert!(text.contains("--TESTBOUNDARY\r\nContent-Disposition: form-data; name=\"expire\"\r\n\r\n600\r\n"));
        assert!(text.contains("filename=\"ace_clip.mp4\"\r\nContent-Type: video/mp4\r\n\r\nFAKE_MP4\r\n--TESTBOUNDARY--\r\n"));
    }
}
