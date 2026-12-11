use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

/// Returns the current user's home directory on all supported platforms.
pub fn home_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let value = std::env::var_os("USERPROFILE");
    #[cfg(not(target_os = "windows"))]
    let value = std::env::var_os("HOME");
    value.map(PathBuf::from).filter(|path| path.is_absolute())
}

/// Returns the XDG data directory, defaulting to ~/.local/share.
#[cfg(target_os = "linux")]
pub fn xdg_data_home() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| home_dir().map(|home| home.join(".local/share")))
}

#[cfg(not(target_os = "linux"))]
pub fn xdg_data_home() -> Option<PathBuf> {
    None
}

/// Suppresses console window creation on Windows; no-op on Unix.
pub fn no_window(cmd: &mut Command) -> &mut Command {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Makes the OS kill `child` when Kuro exits, even on a crash or a forced
/// kill, so a capture ffmpeg never keeps recording in the background. Windows
/// only (Job Object with KILL_ON_JOB_CLOSE, whose handle dies with Kuro).
pub fn tie_to_app_lifetime(child: &std::process::Child) {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::io::AsRawHandle;
        use std::sync::OnceLock;
        use windows::core::PCWSTR;
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::System::JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation,
            SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        };

        // Stored as an integer: HANDLE is not Sync. Never closed on purpose.
        static JOB: OnceLock<Option<usize>> = OnceLock::new();
        let job = JOB.get_or_init(|| unsafe {
            let job = CreateJobObjectW(None, PCWSTR::null()).ok()?;
            let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                &info as *const _ as *const std::ffi::c_void,
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
            .ok()?;
            Some(job.0 as usize)
        });
        if let Some(job) = *job {
            unsafe {
                let _ = AssignProcessToJobObject(
                    HANDLE(job as *mut std::ffi::c_void),
                    HANDLE(child.as_raw_handle()),
                );
            }
        }
    }
    #[cfg(not(target_os = "windows"))]
    let _ = child;
}

/// Opens a folder in the OS native file manager.
pub fn open_folder(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let mut cmd = Command::new("explorer.exe");
        cmd.arg(path);
        no_window(&mut cmd);
        cmd.spawn()
            .map_err(|e| format!("Impossible d'ouvrir le dossier: {e}"))?;
        return Ok(());
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(path)
            .spawn()
            .map_err(|e| format!("Failed to open folder: {e}"))?;
        return Ok(());
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map_err(|e| format!("Failed to open folder: {e}"))?;
        return Ok(());
    }
}

/// Launches a URI or file with the OS default handler.
pub fn open_uri(uri: &str) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        // Not `cmd /C start`: cmd treats `&` in URIs (e.g. Epic's
        // `?action=launch&silent=true`) as a command separator.
        let mut cmd = Command::new("rundll32.exe");
        cmd.args(["url.dll,FileProtocolHandler", uri]);
        no_window(&mut cmd);
        cmd.spawn()
            .map_err(|e| format!("Impossible d'ouvrir {uri}: {e}"))?;
        return Ok(());
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(uri)
            .spawn()
            .map_err(|e| format!("Failed to open {uri}: {e}"))?;
        return Ok(());
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(uri)
            .spawn()
            .map_err(|e| format!("Failed to open {uri}: {e}"))?;
        return Ok(());
    }
}

/// Parses an ISO-8601 timestamp (`2024-05-01T18:22:10.123Z`, optional offset)
/// into Unix seconds. Returns None for anything unparsable.
pub fn parse_iso8601_secs(raw: &str) -> Option<u64> {
    let s = raw.trim();
    let date = s.get(..10)?;
    let mut dp = date.split('-');
    let y: i64 = dp.next()?.parse().ok()?;
    let m: i64 = dp.next()?.parse().ok()?;
    let d: i64 = dp.next()?.parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let (mut hh, mut mm, mut ss, mut offset_secs) = (0i64, 0i64, 0i64, 0i64);
    if let Some(rest) = s.get(11..) {
        let time = rest.get(..8).unwrap_or("");
        let mut tp = time.split(':');
        hh = tp.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        mm = tp.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        ss = tp.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        // Timezone offset like +02:00 / -0500 after the seconds (and fraction).
        let tail = rest.get(8..).unwrap_or("");
        if let Some(idx) = tail.find(['+', '-']) {
            let sign = if tail.as_bytes()[idx] == b'-' { -1 } else { 1 };
            let digits: String = tail[idx + 1..].chars().filter(|c| c.is_ascii_digit()).collect();
            if digits.len() >= 4 {
                let oh: i64 = digits[..2].parse().unwrap_or(0);
                let om: i64 = digits[2..4].parse().unwrap_or(0);
                offset_secs = sign * (oh * 3600 + om * 60);
            }
        }
    }
    // Days from civil (Howard Hinnant).
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = if y2 >= 0 { y2 } else { y2 - 399 } / 400;
    let yoe = y2 - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let secs = days * 86_400 + hh * 3600 + mm * 60 + ss - offset_secs;
    u64::try_from(secs).ok()
}

/// The user's home directory.
pub fn home_dir() -> Option<std::path::PathBuf> {
    #[cfg(target_os = "windows")]
    let var = "USERPROFILE";
    #[cfg(not(target_os = "windows"))]
    let var = "HOME";
    std::env::var_os(var)
        .filter(|v| !v.is_empty())
        .map(std::path::PathBuf::from)
}

/// `$XDG_CONFIG_HOME` or `~/.config` (Linux/macOS-style config root).
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn xdg_config_home() -> Option<std::path::PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| home_dir().map(|h| h.join(".config")))
}

/// `$XDG_DATA_HOME` or `~/.local/share`.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn xdg_data_home() -> Option<std::path::PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| home_dir().map(|h| h.join(".local/share")))
}

/// Finds an executable on PATH.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn which(bin: &str) -> Option<std::path::PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(bin))
        .find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso8601_parsing() {
        assert_eq!(parse_iso8601_secs("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(parse_iso8601_secs("2024-03-01T12:00:00.500Z"), Some(1_709_294_400));
        assert_eq!(parse_iso8601_secs("2024-03-01T14:00:00+02:00"), Some(1_709_294_400));
        assert_eq!(parse_iso8601_secs("2024-03-01"), Some(1_709_251_200));
        assert_eq!(parse_iso8601_secs("garbage"), None);
    }
}

/// Windows executable path hidden in a Wine/Proton process command line, as a unix path.
/// Native processes return `None`; their own exe path is already accurate.
#[cfg(target_os = "linux")]
pub fn wine_exe_hint(pid: u32) -> Option<std::path::PathBuf> {
    let raw = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    for arg in raw.split(|b| *b == 0) {
        let s = String::from_utf8_lossy(arg).to_string();
        if !s.to_ascii_lowercase().ends_with(".exe") {
            continue;
        }
        let unix = if s.len() > 2 && s.as_bytes()[1] == b':' {
            s[2..].replace('\\', "/")
        } else {
            s.replace('\\', "/")
        };
        if unix.starts_with('/') {
            return Some(std::path::PathBuf::from(unix));
        }
    }
    None
}

#[cfg(not(target_os = "linux"))]
pub fn wine_exe_hint(_pid: u32) -> Option<std::path::PathBuf> {
    None
}

/// `SteamAppId` exported by Steam into the environment of games it launches (Proton or native).
#[cfg(target_os = "linux")]
pub fn steam_app_id_of(pid: u32) -> Option<String> {
    let raw = std::fs::read(format!("/proc/{pid}/environ")).ok()?;
    raw.split(|b| *b == 0).find_map(|kv| {
        let s = String::from_utf8_lossy(kv);
        s.strip_prefix("SteamAppId=")
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty() && v != "0")
    })
}

#[cfg(not(target_os = "linux"))]
pub fn steam_app_id_of(_pid: u32) -> Option<String> {
    None
}

/// True when `bin` exists in PATH.
pub fn has_tool(bin: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|dir| dir.join(bin).is_file() || dir.join(format!("{bin}.exe")).is_file()))
        .unwrap_or(false)
}

/// What this OS/machine can actually do, so the UI only offers working features.
#[derive(serde::Serialize)]
pub struct PlatformInfo {
    pub os: &'static str,
    /// Game sources that can be detected here (always includes steam and local).
    pub launchers: Vec<&'static str>,
    pub hyperboost: bool,
    pub timer_resolution: bool,
    pub directx: bool,
    pub windows_game_mode: bool,
    pub game_dvr: bool,
    pub mouse_accel: bool,
    pub power_profile: bool,
    pub ram_trim: bool,
    pub eco_qos: bool,
    pub cpu_sets: bool,
    pub replay_capture: bool,
    pub ffmpeg: bool,
    pub ocr: bool,
    pub screenshot: bool,
    pub system_audio_capture: bool,
}

pub fn platform_info() -> PlatformInfo {
    let ffmpeg = has_tool("ffmpeg");

    #[cfg(target_os = "windows")]
    {
        return PlatformInfo {
            os: "windows",
            launchers: vec!["steam", "epic", "riot", "battlenet", "ubisoft", "ea", "rockstar", "recomp", "gog", "xbox", "roblox", "local"],
            hyperboost: true,
            timer_resolution: true,
            directx: true,
            windows_game_mode: true,
            game_dvr: true,
            mouse_accel: true,
            power_profile: true,
            ram_trim: true,
            eco_qos: true,
            cpu_sets: true,
            replay_capture: ffmpeg,
            ffmpeg,
            ocr: true,
            screenshot: ffmpeg,
            system_audio_capture: true,
        };
    }

    #[cfg(target_os = "linux")]
    {
        let wayland_only = std::env::var_os("WAYLAND_DISPLAY").is_some() && std::env::var_os("DISPLAY").is_none();
        return PlatformInfo {
            os: "linux",
            launchers: vec!["steam", "epic", "gog", "recomp", "roblox", "local"],
            hyperboost: true,
            timer_resolution: false,
            directx: false,
            windows_game_mode: false,
            game_dvr: false,
            mouse_accel: has_tool("gsettings"),
            power_profile: has_tool("powerprofilesctl"),
            ram_trim: unsafe { libc::geteuid() } == 0,
            eco_qos: true,
            cpu_sets: true,
            replay_capture: ffmpeg && !wayland_only,
            ffmpeg,
            ocr: has_tool("tesseract"),
            screenshot: ffmpeg || has_tool("grim") || has_tool("spectacle") || has_tool("gnome-screenshot"),
            system_audio_capture: has_tool("pactl"),
        };
    }

    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        PlatformInfo {
            os: "macos",
            launchers: vec!["steam", "epic", "recomp", "roblox", "local"],
            hyperboost: false,
            timer_resolution: false,
            directx: false,
            windows_game_mode: false,
            game_dvr: false,
            mouse_accel: false,
            power_profile: false,
            ram_trim: false,
            eco_qos: false,
            cpu_sets: false,
            replay_capture: false,
            ffmpeg,
            ocr: has_tool("tesseract"),
            screenshot: true,
            system_audio_capture: false,
        }
    }
}
