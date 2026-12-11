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
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", "start", "", uri]);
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
            launchers: vec!["steam", "epic", "riot", "battlenet", "ubisoft", "ea", "gog", "xbox", "local"],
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
            launchers: vec!["steam", "epic", "gog", "local"],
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
            launchers: vec!["steam", "epic", "local"],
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
