use std::path::Path;
use std::process::Command;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x08000000;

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
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn xdg_config_home() -> Option<std::path::PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| home_dir().map(|h| h.join(".config")))
}

/// `$XDG_DATA_HOME` or `~/.local/share`.
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub fn xdg_data_home() -> Option<std::path::PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .filter(|v| !v.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| home_dir().map(|h| h.join(".local/share")))
}

/// Finds an executable on PATH.
#[cfg_attr(target_os = "windows", allow(dead_code))]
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
