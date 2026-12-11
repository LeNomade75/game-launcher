//! Launcher detection report: what was checked, where, and what was found.
//! The exported text is sanitized so it can be shared in a bug report.

use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
pub struct Probe {
    /// "path", "registry" or "info".
    pub kind: &'static str,
    pub target: String,
    pub found: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct LauncherDiag {
    pub id: &'static str,
    pub name: &'static str,
    /// Whether this launcher can be detected on the current OS.
    pub supported: bool,
    pub detected: bool,
    pub games: usize,
    pub probes: Vec<Probe>,
    pub hint: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiagnosticsReport {
    pub app_version: &'static str,
    pub os: &'static str,
    pub arch: &'static str,
    pub generated_at_unix: u64,
    pub launchers: Vec<LauncherDiag>,
}

fn path_probe(p: &Path) -> Probe {
    Probe {
        kind: "path",
        target: p.to_string_lossy().to_string(),
        found: p.exists(),
    }
}

#[cfg(target_os = "windows")]
fn reg_probe(hive: &str, path: &str) -> Probe {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;
    let h = if hive == "HKCU" { HKEY_CURRENT_USER } else { HKEY_LOCAL_MACHINE };
    Probe {
        kind: "registry",
        target: format!("{hive}\\{path}"),
        found: RegKey::predef(h).open_subkey(path).is_ok(),
    }
}

#[cfg(target_os = "windows")]
fn windows_launchers(counts: &HashMap<String, usize>) -> Vec<LauncherDiag> {
    let pd = std::env::var("ProgramData").unwrap_or_else(|_| r"C:\ProgramData".to_string());
    let uninstall = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";
    let defs: Vec<(&'static str, &'static str, Vec<Probe>)> = vec![
        (
            "riot",
            "Riot Games",
            vec![path_probe(&Path::new(&pd).join("Riot Games").join("RiotClientInstalls.json"))],
        ),
        (
            "battlenet",
            "Battle.net",
            vec![
                reg_probe("HKLM", &format!(r"{uninstall}\Battle.net")),
                path_probe(Path::new(r"C:\Program Files (x86)\Battle.net\Battle.net.exe")),
            ],
        ),
        (
            "ubisoft",
            "Ubisoft Connect",
            vec![
                reg_probe("HKLM", r"SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs"),
                reg_probe("HKLM", r"SOFTWARE\Ubisoft\Launcher\Installs"),
            ],
        ),
        (
            "gog",
            "GOG Galaxy",
            vec![
                reg_probe("HKLM", r"SOFTWARE\WOW6432Node\GOG.com\Games"),
                reg_probe("HKLM", r"SOFTWARE\GOG.com\Games"),
            ],
        ),
        (
            "ea",
            "EA app",
            vec![
                reg_probe("HKLM", r"SOFTWARE\WOW6432Node\EA Games"),
                reg_probe("HKLM", r"SOFTWARE\EA Games"),
            ],
        ),
        (
            "rockstar",
            "Rockstar Games Launcher",
            vec![
                reg_probe("HKLM", r"SOFTWARE\WOW6432Node\Rockstar Games\Launcher"),
                reg_probe("HKLM", r"SOFTWARE\Rockstar Games\Launcher"),
            ],
        ),
        (
            "xbox",
            "Xbox / Game Pass",
            ('C'..='Z')
                .map(|d| path_probe(Path::new(&format!(r"{d}:\XboxGames"))))
                .filter(|p| p.found)
                .chain(std::iter::once(path_probe(Path::new(
                    r"C:\Program Files\ModifiableWindowsApps",
                ))))
                .collect(),
        ),
    ];
    defs.into_iter()
        .map(|(id, name, probes)| finish(id, name, true, probes, counts, ""))
        .collect()
}

fn finish(
    id: &'static str,
    name: &'static str,
    supported: bool,
    probes: Vec<Probe>,
    counts: &HashMap<String, usize>,
    extra_hint: &str,
) -> LauncherDiag {
    let games = counts.get(id).copied().unwrap_or(0);
    let found_any = probes.iter().any(|p| p.found);
    let detected = supported && (games > 0 || found_any);
    let hint = if !supported {
        "Not supported on this OS".to_string()
    } else if !extra_hint.is_empty() {
        extra_hint.to_string()
    } else if !found_any && games == 0 {
        "Launcher not found: none of the checked locations exist".to_string()
    } else if games == 0 {
        "Launcher found, but no installed games were read from it".to_string()
    } else {
        String::new()
    };
    LauncherDiag { id, name, supported, detected, games, probes, hint }
}

pub fn build_report(games: &[crate::models::Game]) -> DiagnosticsReport {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for g in games {
        *counts.entry(g.source.clone()).or_insert(0) += 1;
    }
    let supported = crate::platform::platform_info().launchers;
    let is_supported = |id: &str| supported.contains(&id);
    let mut launchers = Vec::new();

    // Steam
    let mut steam = Vec::new();
    #[cfg(target_os = "windows")]
    steam.push(reg_probe("HKCU", r"Software\Valve\Steam"));
    #[cfg(not(target_os = "windows"))]
    if let Some(home) = crate::platform::home_dir() {
        #[cfg(target_os = "macos")]
        steam.push(path_probe(&home.join("Library/Application Support/Steam")));
        #[cfg(not(target_os = "macos"))]
        for rel in [
            ".local/share/Steam",
            ".steam/steam",
            ".steam/root",
            ".var/app/com.valvesoftware.Steam/.local/share/Steam",
        ] {
            steam.push(path_probe(&home.join(rel)));
        }
    }
    if let Some(sp) = crate::steam_local::detect_steam_path() {
        steam.push(path_probe(&sp.join("steamapps").join("libraryfolders.vdf")));
    }
    launchers.push(finish("steam", "Steam", true, steam, &counts, ""));

    // Epic
    let mut epic = Vec::new();
    #[cfg(target_os = "windows")]
    {
        epic.push(reg_probe("HKLM", r"SOFTWARE\Epic Games\EpicGamesLauncher"));
        epic.push(reg_probe("HKLM", r"SOFTWARE\WOW6432Node\Epic Games\EpicGamesLauncher"));
        let pd = std::env::var("PROGRAMDATA").unwrap_or_else(|_| r"C:\ProgramData".to_string());
        epic.push(path_probe(&Path::new(&pd).join(r"Epic\EpicGamesLauncher\Data\Manifests")));
    }
    #[cfg(target_os = "macos")]
    if let Some(home) = crate::platform::home_dir() {
        epic.push(path_probe(&home.join("Library/Application Support/Epic/EpicGamesLauncher/Data/Manifests")));
        epic.push(path_probe(&home.join("Library/Application Support/Epic/UnrealEngineLauncher/LauncherInstalled.dat")));
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(data) = crate::platform::xdg_data_home() {
            let native = data.join("com.epicgames.eglv2");
            epic.push(path_probe(&native));
            epic.push(path_probe(&native.join("installations.jsonl")));
        }
        if let Some(cfg) = crate::platform::xdg_config_home() {
            epic.push(path_probe(&cfg.join("heroic/legendaryConfig/legendary/installed.json")));
            epic.push(path_probe(&cfg.join("legendary/installed.json")));
        }
        if let Some(home) = crate::platform::home_dir() {
            epic.push(path_probe(&home.join(
                ".var/app/com.heroicgameslauncher.hgl/config/heroic/legendaryConfig/legendary/installed.json",
            )));
        }
        epic.push(Probe {
            kind: "info",
            target: "heroic binary on PATH".to_string(),
            found: crate::platform::which("heroic").is_some(),
        });
    }
    launchers.push(finish("epic", "Epic Games", is_supported("epic"), epic, &counts, ""));

    #[cfg(target_os = "windows")]
    launchers.extend(windows_launchers(&counts));

    // RecompLauncher: its library.json, on every OS.
    let mut recomp = Vec::new();
    #[cfg(target_os = "windows")]
    if let Some(appdata) = std::env::var_os("APPDATA") {
        recomp.push(path_probe(&Path::new(&appdata).join("com.recomplauncher.app").join("library.json")));
    }
    #[cfg(not(target_os = "windows"))]
    if let Some(home) = crate::platform::home_dir() {
        #[cfg(target_os = "macos")]
        recomp.push(path_probe(&home.join("Library/Application Support/com.recomplauncher.app/library.json")));
        #[cfg(not(target_os = "macos"))]
        {
            let data = crate::platform::xdg_data_home().unwrap_or_else(|| home.join(".local/share"));
            recomp.push(path_probe(&data.join("com.recomplauncher.app/library.json")));
            recomp.push(path_probe(&home.join(
                ".var/app/com.recomplauncher.RecompLauncher/data/com.recomplauncher.app/library.json",
            )));
        }
    }
    launchers.push(finish("recomp", "RecompLauncher", is_supported("recomp"), recomp, &counts, ""));

    #[cfg(not(target_os = "windows"))]
    {
        let mut gog = Vec::new();
        #[cfg(target_os = "linux")]
        if let Some(cfg) = crate::platform::xdg_config_home() {
            gog.push(path_probe(&cfg.join("heroic/gog_store/installed.json")));
            gog.push(path_probe(&cfg.join("heroic/gogdlConfig")));
        }
        launchers.push(finish("gog", "GOG (Heroic)", is_supported("gog"), gog, &counts, ""));
        for (id, name) in [
            ("riot", "Riot Games"),
            ("battlenet", "Battle.net"),
            ("ubisoft", "Ubisoft Connect"),
            ("ea", "EA app"),
            ("rockstar", "Rockstar Games Launcher"),
            ("xbox", "Xbox / Game Pass"),
        ] {
            launchers.push(finish(id, name, false, Vec::new(), &counts, ""));
        }
    }

    DiagnosticsReport {
        app_version: env!("CARGO_PKG_VERSION"),
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        generated_at_unix: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
        launchers,
    }
}

/// Replaces the home directory, user name, machine name and long hex ids
/// (account / installation ids) with placeholders.
pub fn sanitize(text: &str) -> String {
    let mut out = text.to_string();
    let user = std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_default();
    let host = std::env::var("HOSTNAME")
        .or_else(|_| std::env::var("COMPUTERNAME"))
        .or_else(|_| std::fs::read_to_string("/etc/hostname").map(|s| s.trim().to_string()))
        .unwrap_or_default();

    if let Some(home) = crate::platform::home_dir() {
        let home = home.to_string_lossy().to_string();
        // Serialized JSON escapes backslashes.
        for variant in [home.clone(), home.replace('\\', "\\\\"), home.replace('\\', "/")] {
            out = replace_ci(&out, &variant, "<HOME>");
        }
    }
    for (needle, tag) in [(user, "<USER>"), (host, "<HOST>")] {
        if needle.len() >= 3 {
            out = replace_ci(&out, &needle, tag);
        }
    }
    redact_hex_ids(&out)
}

fn replace_ci(haystack: &str, needle: &str, with: &str) -> String {
    if needle.is_empty() {
        return haystack.to_string();
    }
    let (h, n) = (haystack.to_lowercase(), needle.to_lowercase());
    // to_lowercase can change byte length for non-ASCII; fall back to exact match then.
    if h.len() != haystack.len() {
        return haystack.replace(needle, with);
    }
    let mut out = String::with_capacity(haystack.len());
    let mut last = 0;
    for (i, _) in h.match_indices(&n) {
        if i < last {
            continue;
        }
        out.push_str(&haystack[last..i]);
        out.push_str(with);
        last = i + n.len();
    }
    out.push_str(&haystack[last..]);
    out
}

fn redact_hex_ids(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_hexdigit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_hexdigit() {
                i += 1;
            }
            if i - start >= 32 {
                out.push_str("<ID>");
            } else {
                out.push_str(&text[start..i]);
            }
        } else {
            // Copy one full char.
            let ch = text[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

/// Human-readable, sanitized report.
pub fn render_text(report: &DiagnosticsReport) -> String {
    let mut s = format!(
        "Kuro launcher detection report\nversion {} · {} {}\n",
        report.app_version, report.os, report.arch
    );
    for l in &report.launchers {
        let status = if !l.supported {
            "NOT SUPPORTED"
        } else if l.detected {
            "DETECTED"
        } else {
            "NOT DETECTED"
        };
        s.push_str(&format!("\n[{status}] {} ({}) · {} game(s)\n", l.name, l.id, l.games));
        if !l.hint.is_empty() {
            s.push_str(&format!("  note: {}\n", l.hint));
        }
        for p in &l.probes {
            s.push_str(&format!(
                "  {} {} {}\n",
                if p.found { "[ok]     " } else { "[missing]" },
                p.kind,
                p.target
            ));
        }
    }
    sanitize(&s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_hex_ids() {
        let s = redact_hex_ids("a/497ba4c2cc69493d8d477c5de7bf5a4e/b deadbeef");
        assert_eq!(s, "a/<ID>/b deadbeef");
    }

    #[test]
    fn replaces_case_insensitively() {
        assert_eq!(replace_ci(r"C:\Users\Bob\x bob", "bob", "<USER>"), r"C:\Users\<USER>\x <USER>");
    }
}
