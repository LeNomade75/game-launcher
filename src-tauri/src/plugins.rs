//! Optional plugins add extra games to the library when enabled in Settings → Plugins.
//! Prism Launcher is enabled by default; CurseForge and Modrinth are opt-in.
//!
//! Minecraft plugins (one library entry per instance / modpack):
//! - Prism Launcher  — Windows, macOS & Linux (incl. Flatpak). Launches the instance
//!   directly with `prismlauncher --launch <instance>`.
//! - CurseForge      — Windows. The app has no public "launch instance"
//!   command, so PLAY opens CurseForge; playtime is still tracked.
//! - Modrinth App    — Windows. Same as CurseForge: opens the app.
//!
//! A running instance is recognised by its Java process, whose arguments or
//! working directory point inside the instance folder.

use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::UNIX_EPOCH;

use crate::launchers_local::curated_external_artwork;
use crate::models::Game;
use crate::proc_scan::{is_java_process, ProcSnapshot};

pub const PLUGIN_PRISM: &str = "minecraft_prism";
pub const PLUGIN_CURSEFORGE: &str = "minecraft_curseforge";
pub const PLUGIN_MODRINTH: &str = "minecraft_modrinth";

const SOURCE_PRISM: &str = "prism";
const SOURCE_CURSEFORGE: &str = "curseforge";
const SOURCE_MODRINTH: &str = "modrinth";

const ID_PREFIX: &str = "mc_";

#[derive(Debug, Clone, Serialize)]
pub struct PluginInfo {
    pub id: String,
    pub name: String,
    /// Group shown in the UI, e.g. "minecraft".
    pub category: String,
    /// Operating systems the plugin works on: "windows", "macos", "linux".
    pub platforms: Vec<String>,
    /// Whether the plugin can run on this OS.
    pub supported: bool,
    pub enabled: bool,
    /// Whether the launcher's data folder was found on this PC.
    pub detected: bool,
    pub data_path: Option<String>,
    pub instance_count: usize,
    /// True when PLAY starts the instance itself (not just the launcher app).
    pub direct_launch: bool,
}

struct PluginDef {
    id: &'static str,
    name: &'static str,
    windows: bool,
    macos: bool,
    linux: bool,
    direct_launch: bool,
}

const PLUGINS: &[PluginDef] = &[
    PluginDef {
        id: PLUGIN_PRISM,
        name: "Prism Launcher",
        windows: true,
        macos: true,
        linux: true,
        direct_launch: true,
    },
    PluginDef {
        id: PLUGIN_CURSEFORGE,
        name: "CurseForge",
        windows: true,
        macos: false,
        linux: false,
        direct_launch: false,
    },
    PluginDef {
        id: PLUGIN_MODRINTH,
        name: "Modrinth App",
        windows: true,
        macos: false,
        linux: false,
        direct_launch: false,
    },
];

fn def_supported(def: &PluginDef) -> bool {
    (cfg!(target_os = "windows") && def.windows)
        || (cfg!(target_os = "macos") && def.macos)
        || (cfg!(target_os = "linux") && def.linux)
}

pub fn is_known_plugin(id: &str) -> bool {
    PLUGINS.iter().any(|p| p.id == id)
}

pub fn is_plugin_source(source: &str) -> bool {
    matches!(source, SOURCE_PRISM | SOURCE_CURSEFORGE | SOURCE_MODRINTH)
}

pub fn is_plugin_id(id: &str) -> bool {
    id.starts_with(ID_PREFIX)
}

fn is_enabled(enabled: &[String], id: &str) -> bool {
    enabled.iter().any(|e| e == id)
}

pub fn list_plugins(enabled: &[String]) -> Vec<PluginInfo> {
    PLUGINS
        .iter()
        .map(|def| {
            let supported = def_supported(def);
            let roots = if supported { data_roots(def.id) } else { Vec::new() };
            let instance_count = if supported && is_enabled(enabled, def.id) {
                scan_plugin(def.id).len()
            } else {
                0
            };
            PluginInfo {
                id: def.id.to_string(),
                name: def.name.to_string(),
                category: "minecraft".to_string(),
                platforms: [("windows", def.windows), ("macos", def.macos), ("linux", def.linux)]
                    .iter()
                    .filter(|(_, on)| *on)
                    .map(|(os, _)| os.to_string())
                    .collect(),
                supported,
                enabled: is_enabled(enabled, def.id),
                detected: !roots.is_empty(),
                data_path: roots.first().map(|r| r.to_string_lossy().to_string()),
                instance_count,
                direct_launch: def.direct_launch,
            }
        })
        .collect()
}

/// Games contributed by every enabled plugin supported on this OS.
pub fn scan_plugin_games(enabled: &[String]) -> Vec<Game> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for def in PLUGINS {
        if !def_supported(def) || !is_enabled(enabled, def.id) {
            continue;
        }
        for g in scan_plugin(def.id) {
            if seen.insert(g.id.clone()) {
                out.push(g);
            }
        }
    }
    out
}

fn scan_plugin(id: &str) -> Vec<Game> {
    match id {
        PLUGIN_PRISM => scan_prism(),
        PLUGIN_CURSEFORGE => scan_curseforge(),
        PLUGIN_MODRINTH => scan_modrinth(),
        _ => Vec::new(),
    }
}

fn data_roots(id: &str) -> Vec<PathBuf> {
    match id {
        PLUGIN_PRISM => prism_data_dirs(),
        PLUGIN_CURSEFORGE => curseforge_instance_roots(),
        PLUGIN_MODRINTH => modrinth_data_dirs(),
        _ => Vec::new(),
    }
}

/* -------------------------------------------------------------------------
   Shared helpers
   ------------------------------------------------------------------------- */

fn slugify(s: &str) -> String {
    let mut out = String::new();
    let mut prev_us = false;
    for ch in s.chars() {
        if ch.is_alphanumeric() {
            out.extend(ch.to_lowercase());
            prev_us = false;
        } else if !prev_us && !out.is_empty() {
            out.push('_');
            prev_us = true;
        }
    }
    out.trim_matches('_').to_string()
}

fn env_dir(var: &str) -> Option<PathBuf> {
    std::env::var_os(var)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

fn mtime_secs(p: &Path) -> u64 {
    fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Size of the files directly in `dir` plus its `mods` folder: cheap enough to
/// run on every library refresh, and it covers what makes modpacks big.
fn instance_size(game_dir: &Path) -> u64 {
    let mut total = 0u64;
    for dir in [game_dir.to_path_buf(), game_dir.join("mods")] {
        if let Ok(entries) = fs::read_dir(&dir) {
            for e in entries.flatten() {
                if let Ok(meta) = e.metadata() {
                    if meta.is_file() {
                        total = total.saturating_add(meta.len());
                    }
                }
            }
        }
    }
    total
}

/// Last time the instance wrote a game log: a launcher-independent fallback
/// for "last played".
fn last_log_time(game_dir: &Path) -> u64 {
    mtime_secs(&game_dir.join("logs").join("latest.log"))
}

fn loader_label(raw: &str) -> Option<&'static str> {
    let l = raw.to_ascii_lowercase();
    if l.contains("neoforge") || l.contains("neoforged") {
        Some("NeoForge")
    } else if l.contains("forge") {
        Some("Forge")
    } else if l.contains("quilt") {
        Some("Quilt")
    } else if l.contains("fabric") {
        Some("Fabric")
    } else {
        None
    }
}

fn instance_tag(launcher: &str, mc_version: &str, loader: Option<&str>) -> String {
    let mut parts = vec![launcher.to_string()];
    if !mc_version.trim().is_empty() {
        parts.push(mc_version.trim().to_string());
    }
    if let Some(l) = loader {
        parts.push(l.to_string());
    }
    parts.join(" · ")
}

struct InstanceInfo {
    source: &'static str,
    key: String,
    name: String,
    /// Folder that identifies the running game (instance root).
    instance_dir: PathBuf,
    /// The .minecraft folder (logs, mods...).
    game_dir: PathBuf,
    tag: String,
    last_played: u64,
    playtime_minutes: u64,
    icon_path: Option<PathBuf>,
}

fn instance_to_game(info: InstanceInfo) -> Game {
    let (hero_url, cover_url) =
        curated_external_artwork("minecraft", "Minecraft").unwrap_or_default();
    let icon_url = info
        .icon_path
        .as_ref()
        .filter(|p| p.is_file())
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| cover_url.clone());
    let last_played = info.last_played.max(last_log_time(&info.game_dir));
    let slug = slugify(&info.key);
    Game {
        id: format!("{ID_PREFIX}{}_{slug}", info.source),
        // "minecraft_*" resolves curated artwork and details for the hero view.
        appid: Some(format!("minecraft_{}_{slug}", info.source)),
        name: info.name,
        source: info.source.to_string(),
        size_on_disk: instance_size(&info.game_dir),
        last_played,
        playtime_minutes: info.playtime_minutes,
        playtime_2weeks_minutes: 0,
        exe_path: None,
        install_dir: Some(info.instance_dir.to_string_lossy().to_string()),
        hero_url,
        logo_url: String::new(),
        cover_url,
        icon_url,
        is_favorite: false,
        tag: info.tag,
    }
}

/* -------------------------------------------------------------------------
   Prism Launcher (Windows, macOS & Linux)
   ------------------------------------------------------------------------- */

fn prism_data_dirs() -> Vec<PathBuf> {
    #[allow(unused_mut)]
    let mut candidates: Vec<PathBuf> = Vec::new();
    #[cfg(target_os = "windows")]
    {
        if let Some(appdata) = env_dir("APPDATA") {
            candidates.push(appdata.join("PrismLauncher"));
        }
        // Portable installs keep their data next to the executable.
        if let Some(exe) = find_prism_exe_windows() {
            if let Some(dir) = exe.parent() {
                if dir.join("portable.txt").exists() {
                    candidates.push(dir.to_path_buf());
                }
            }
        }
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(data) = crate::platform::xdg_data_home() {
            candidates.push(data.join("PrismLauncher"));
        }
        if let Some(home) = crate::platform::home_dir() {
            candidates.push(home.join(".var/app/org.prismlauncher.PrismLauncher/data/PrismLauncher"));
        }
    }
    #[cfg(target_os = "macos")]
    if let Some(home) = crate::platform::home_dir() {
        candidates.push(home.join("Library/Application Support/PrismLauncher"));
    }
    let mut seen = HashSet::new();
    candidates
        .into_iter()
        .filter(|d| d.join("prismlauncher.cfg").is_file() || d.join("instances").is_dir())
        .filter(|d| seen.insert(d.clone()))
        .collect()
}

/// Minimal INI reader for Prism's `key=value` files (sections ignored).
pub fn parse_ini_values(raw: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('[') || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let v = v.trim();
            let v = v
                .strip_prefix('"')
                .and_then(|x| x.strip_suffix('"'))
                .unwrap_or(v);
            map.insert(k.trim().to_string(), v.to_string());
        }
    }
    map
}

fn resolve_cfg_dir(data_dir: &Path, cfg: &HashMap<String, String>, key: &str, default: &str) -> PathBuf {
    let raw = cfg.get(key).map(|s| s.trim()).filter(|s| !s.is_empty()).unwrap_or(default);
    let p = PathBuf::from(raw);
    if p.is_absolute() {
        p
    } else {
        data_dir.join(p)
    }
}

/// Minecraft version and mod loader from `mmc-pack.json`.
pub fn parse_mmc_pack(raw: &str) -> (String, Option<&'static str>) {
    let Ok(json) = serde_json::from_str::<serde_json::Value>(raw) else {
        return (String::new(), None);
    };
    let mut version = String::new();
    let mut loader = None;
    if let Some(components) = json.get("components").and_then(|c| c.as_array()) {
        for c in components {
            let uid = c.get("uid").and_then(|v| v.as_str()).unwrap_or("");
            if uid == "net.minecraft" {
                version = c
                    .get("version")
                    .or_else(|| c.get("cachedVersion"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
            } else if loader.is_none() {
                loader = loader_label(uid);
            }
        }
    }
    (version, loader)
}

fn find_icon(icons_dir: &Path, key: &str) -> Option<PathBuf> {
    if key.is_empty() {
        return None;
    }
    for ext in ["png", "jpg", "jpeg", "webp", "ico", "svg"] {
        let p = icons_dir.join(format!("{key}.{ext}"));
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

fn scan_prism() -> Vec<Game> {
    // Reuse the fork's established Prism scanner to preserve instance IDs,
    // configured instance directories, artwork, and existing playtime history.
    crate::launchers_local::scan_prism_games()
}

fn scan_prism_dir(data_dir: &Path) -> Vec<Game> {
    let mut out = Vec::new();
    {
        let data_dir = data_dir.to_path_buf();
        let cfg = fs::read_to_string(data_dir.join("prismlauncher.cfg"))
            .map(|raw| parse_ini_values(&raw))
            .unwrap_or_default();
        let instances_dir = resolve_cfg_dir(&data_dir, &cfg, "InstanceDir", "instances");
        let icons_dir = resolve_cfg_dir(&data_dir, &cfg, "IconsDir", "icons");
        let Ok(entries) = fs::read_dir(&instances_dir) else {
            return out;
        };
        for e in entries.flatten() {
            let dir = e.path();
            let folder = e.file_name().to_string_lossy().to_string();
            if folder.starts_with('.') || folder.starts_with('_') || !dir.is_dir() {
                continue;
            }
            let Ok(raw) = fs::read_to_string(dir.join("instance.cfg")) else {
                continue;
            };
            let inst = parse_ini_values(&raw);
            let name = inst
                .get("name")
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| folder.clone());
            let (version, loader) = fs::read_to_string(dir.join("mmc-pack.json"))
                .map(|raw| parse_mmc_pack(&raw))
                .unwrap_or_default();
            let game_dir = [dir.join("minecraft"), dir.join(".minecraft")]
                .into_iter()
                .find(|p| p.is_dir())
                .unwrap_or_else(|| dir.join("minecraft"));
            let last_played = inst
                .get("lastLaunchTime")
                .and_then(|v| v.parse::<u64>().ok())
                .map(|ms| ms / 1000)
                .unwrap_or(0);
            let playtime_minutes = inst
                .get("totalTimePlayed")
                .and_then(|v| v.parse::<u64>().ok())
                .map(|secs| secs / 60)
                .unwrap_or(0);
            let icon_path = inst
                .get("iconKey")
                .and_then(|k| find_icon(&icons_dir, k.trim()));
            out.push(instance_to_game(InstanceInfo {
                source: SOURCE_PRISM,
                key: folder.clone(),
                name,
                instance_dir: dir.clone(),
                game_dir,
                tag: instance_tag("Prism", &version, loader),
                last_played,
                playtime_minutes,
                icon_path,
            }));
        }
    }
    out
}

#[cfg(target_os = "windows")]
fn find_prism_exe_windows() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(local) = env_dir("LOCALAPPDATA") {
        candidates.push(local.join(r"Programs\PrismLauncher\prismlauncher.exe"));
    }
    for var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(pf) = env_dir(var) {
            candidates.push(pf.join(r"PrismLauncher\prismlauncher.exe"));
        }
    }
    if let Some(home) = crate::platform::home_dir() {
        candidates.push(home.join(r"scoop\apps\prismlauncher\current\prismlauncher.exe"));
    }
    candidates.into_iter().find(|p| p.is_file())
}

/// Folder name of the instance, as Prism's `--launch` expects it.
fn prism_instance_id(game: &Game) -> Option<String> {
    game.install_dir
        .as_deref()
        .and_then(|d| Path::new(d).file_name())
        .map(|n| n.to_string_lossy().to_string())
}

/// Prism shipped as an AppImage: taken from its .desktop entry, else searched in common folders.
#[cfg(target_os = "linux")]
fn find_prism_appimage() -> Option<PathBuf> {
    let home = crate::platform::home_dir()?;
    if let Some(apps) = crate::platform::xdg_data_home().map(|d| d.join("applications")) {
        if let Ok(entries) = fs::read_dir(&apps) {
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().to_ascii_lowercase();
                if !name.contains("prism") || !name.ends_with(".desktop") {
                    continue;
                }
                let Ok(raw) = fs::read_to_string(e.path()) else { continue };
                let exec = raw.lines().find_map(|l| l.strip_prefix("Exec="));
                if let Some(path) = exec
                    .map(|x| x.trim().trim_matches('"').split(" %").next().unwrap_or("").trim_matches('"'))
                    .map(PathBuf::from)
                    .filter(|p| p.is_file())
                {
                    return Some(path);
                }
            }
        }
    }
    for dir in [
        home.join("AppImages"),
        home.join("Applications"),
        home.join("Downloads"),
        home.join(".local/bin"),
        home.join("bin"),
    ] {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_ascii_lowercase();
            if name.contains("prism") && name.ends_with(".appimage") && e.path().is_file() {
                return Some(e.path());
            }
        }
    }
    None
}

fn launch_prism(game: &Game) -> Result<(), String> {
    let instance = prism_instance_id(game).ok_or("Prism instance folder not found")?;

    #[cfg(target_os = "windows")]
    {
        let exe = game
            .install_dir
            .as_deref()
            .and_then(|d| Path::new(d).parent()?.parent().map(|p| p.join("prismlauncher.exe")))
            .filter(|p| p.is_file())
            .or_else(find_prism_exe_windows)
            .ok_or("prismlauncher.exe not found")?;
        let mut cmd = Command::new(&exe);
        cmd.args(["--launch", &instance]);
        return cmd
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Prism Launcher: {e}"));
    }

    #[cfg(target_os = "linux")]
    {
        let in_flatpak = game
            .install_dir
            .as_deref()
            .map(|d| d.contains("/.var/app/org.prismlauncher.PrismLauncher/"))
            .unwrap_or(false);
        let native = ["prismlauncher", "PrismLauncher"]
            .iter()
            .find_map(|b| crate::platform::which(b))
            .or_else(find_prism_appimage);
        let mut cmd = match (in_flatpak, native) {
            (false, Some(bin)) => Command::new(bin),
            _ if crate::platform::which("flatpak").is_some() => {
                let mut c = Command::new("flatpak");
                c.args(["run", "org.prismlauncher.PrismLauncher"]);
                c
            }
            (_, Some(bin)) => Command::new(bin),
            _ => return Err("Prism Launcher not found (prismlauncher or flatpak)".to_string()),
        };
        cmd.args(["--launch", &instance]);
        return cmd
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Prism Launcher: {e}"));
    }

    #[cfg(target_os = "macos")]
    {
        let bundle = ["/Applications/Prism Launcher.app", "/Applications/PrismLauncher.app"]
            .iter()
            .map(PathBuf::from)
            .chain(crate::platform::home_dir().map(|h| h.join("Applications/Prism Launcher.app")))
            .find(|p| p.is_dir());
        let mut cmd = match bundle.map(|b| b.join("Contents/MacOS/prismlauncher")) {
            Some(bin) if bin.is_file() => Command::new(bin),
            _ => {
                let mut c = Command::new("open");
                c.args(["-a", "Prism Launcher", "--args"]);
                c
            }
        };
        cmd.args(["--launch", &instance]);
        return cmd
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Prism Launcher: {e}"));
    }

    #[allow(unreachable_code)]
    {
        let _ = instance;
        Err("Prism Launcher is not supported on this OS".to_string())
    }
}

/* -------------------------------------------------------------------------
   CurseForge (Windows)
   ------------------------------------------------------------------------- */

fn curseforge_instance_roots() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(home) = crate::platform::home_dir() {
        candidates.push(home.join("curseforge").join("minecraft").join("Instances"));
        candidates.push(home.join("Documents").join("curseforge").join("minecraft").join("Instances"));
    }
    candidates.into_iter().filter(|p| p.is_dir()).collect()
}

fn scan_curseforge() -> Vec<Game> {
    let mut out = Vec::new();
    for root in curseforge_instance_roots() {
        let Ok(entries) = fs::read_dir(&root) else {
            continue;
        };
        for e in entries.flatten() {
            let dir = e.path();
            let Ok(raw) = fs::read_to_string(dir.join("minecraftinstance.json")) else {
                continue;
            };
            let Ok(json) = serde_json::from_str::<serde_json::Value>(&raw) else {
                continue;
            };
            let folder = e.file_name().to_string_lossy().to_string();
            let name = json
                .get("name")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(&folder)
                .to_string();
            let version = json
                .get("gameVersion")
                .and_then(|v| v.as_str())
                .or_else(|| {
                    json.pointer("/baseModLoader/minecraftVersion")
                        .and_then(|v| v.as_str())
                })
                .unwrap_or("")
                .to_string();
            let loader = json
                .pointer("/baseModLoader/name")
                .and_then(|v| v.as_str())
                .and_then(loader_label);
            let last_played = json
                .get("lastPlayed")
                .and_then(|v| v.as_str())
                .and_then(crate::platform::parse_iso8601_secs)
                .unwrap_or(0);
            let icon_path = json
                .get("profileImagePath")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .map(PathBuf::from);
            out.push(instance_to_game(InstanceInfo {
                source: SOURCE_CURSEFORGE,
                key: folder,
                name,
                instance_dir: dir.clone(),
                game_dir: dir.clone(),
                tag: instance_tag("CurseForge", &version, loader),
                last_played,
                playtime_minutes: 0,
                icon_path,
            }));
        }
    }
    out
}

fn launch_curseforge() -> Result<(), String> {
    let mut candidates = Vec::new();
    if let Some(local) = env_dir("LOCALAPPDATA") {
        candidates.push(local.join("Programs").join("CurseForge Windows").join("CurseForge.exe"));
    }
    if let Some(pf) = env_dir("ProgramFiles") {
        candidates.push(pf.join("CurseForge Windows").join("CurseForge.exe"));
    }
    if let Some(exe) = candidates.into_iter().find(|p| p.is_file()) {
        return Command::new(&exe)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("CurseForge: {e}"));
    }
    // Legacy Overwolf-hosted CurseForge.
    if let Some(pf86) = env_dir("ProgramFiles(x86)") {
        let ow = pf86.join("Overwolf").join("OverwolfLauncher.exe");
        if ow.is_file() {
            return Command::new(ow)
                .args(["-launchapp", "cchhcaiapeikjbdbpfplgmpobbcdkdaphclbmkbj"])
                .spawn()
                .map(|_| ())
                .map_err(|e| format!("CurseForge (Overwolf): {e}"));
        }
    }
    crate::platform::open_uri("curseforge://").map_err(|_| "CurseForge app not found".to_string())
}

/* -------------------------------------------------------------------------
   Modrinth App (Windows)
   ------------------------------------------------------------------------- */

fn modrinth_data_dirs() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Some(appdata) = env_dir("APPDATA") {
        candidates.push(appdata.join("ModrinthApp"));
        candidates.push(appdata.join("com.modrinth.theseus"));
    }
    candidates
        .into_iter()
        .filter(|p| p.join("profiles").is_dir())
        .collect()
}

fn scan_modrinth() -> Vec<Game> {
    let mut out = Vec::new();
    for data_dir in modrinth_data_dirs() {
        let Ok(entries) = fs::read_dir(data_dir.join("profiles")) else {
            continue;
        };
        for e in entries.flatten() {
            let dir = e.path();
            if !dir.is_dir() {
                continue;
            }
            let folder = e.file_name().to_string_lossy().to_string();
            // Newer versions keep metadata in app.db; older ones in profile.json.
            let meta = fs::read_to_string(dir.join("profile.json"))
                .ok()
                .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok());
            let field = |ptr: &str| {
                meta.as_ref()
                    .and_then(|m| m.pointer(ptr))
                    .and_then(|v| v.as_str())
                    .map(str::to_string)
            };
            let name = field("/metadata/name")
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| folder.clone());
            let version = field("/metadata/game_version").unwrap_or_default();
            let loader = field("/metadata/loader").and_then(|l| loader_label(&l));
            let last_played = field("/metadata/last_played")
                .and_then(|s| crate::platform::parse_iso8601_secs(&s))
                .unwrap_or(0);
            let icon_path = field("/metadata/icon")
                .map(PathBuf::from)
                .or_else(|| Some(dir.join("icon.png")));
            out.push(instance_to_game(InstanceInfo {
                source: SOURCE_MODRINTH,
                key: folder,
                name,
                instance_dir: dir.clone(),
                game_dir: dir.clone(),
                tag: instance_tag("Modrinth", &version, loader),
                last_played,
                playtime_minutes: 0,
                icon_path,
            }));
        }
    }
    out
}

fn launch_modrinth() -> Result<(), String> {
    let mut candidates = Vec::new();
    if let Some(local) = env_dir("LOCALAPPDATA") {
        candidates.push(local.join("Modrinth App").join("Modrinth App.exe"));
        candidates.push(local.join("Programs").join("Modrinth App").join("Modrinth App.exe"));
    }
    if let Some(pf) = env_dir("ProgramFiles") {
        candidates.push(pf.join("Modrinth App").join("Modrinth App.exe"));
    }
    let exe = candidates
        .into_iter()
        .find(|p| p.is_file())
        .ok_or("Modrinth App not found")?;
    Command::new(&exe)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Modrinth App: {e}"))
}

/* -------------------------------------------------------------------------
   Launch & process tracking
   ------------------------------------------------------------------------- */

pub fn launch_plugin_game(game: &Game) -> Result<(), String> {
    match game.source.as_str() {
        SOURCE_PRISM => launch_prism(game),
        SOURCE_CURSEFORGE => launch_curseforge(),
        SOURCE_MODRINTH => launch_modrinth(),
        other => Err(format!("Unknown plugin source: {other}")),
    }
}

/// Java processes running this instance.
pub fn plugin_game_pids(game: &Game, snapshot: &ProcSnapshot) -> Vec<u32> {
    let Some(dir) = game.install_dir.as_deref() else {
        return Vec::new();
    };
    snapshot.pids_referencing_dir(Path::new(dir), is_java_process)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_prism_instance_cfg() {
        let raw = "[General]\nInstanceType=OneSix\nname=\"All the Mods 9\"\niconKey=atm9\nlastLaunchTime=1700000000123\ntotalTimePlayed=7260\n";
        let map = parse_ini_values(raw);
        assert_eq!(map.get("name").map(String::as_str), Some("All the Mods 9"));
        assert_eq!(map.get("iconKey").map(String::as_str), Some("atm9"));
        assert_eq!(map.get("totalTimePlayed").map(String::as_str), Some("7260"));
    }

    #[test]
    fn parses_mmc_pack() {
        let raw = r#"{"components":[{"uid":"org.lwjgl3","version":"3.3.1"},{"uid":"net.minecraft","version":"1.20.1"},{"uid":"net.fabricmc.fabric-loader","version":"0.15.0"}],"formatVersion":1}"#;
        assert_eq!(parse_mmc_pack(raw), ("1.20.1".to_string(), Some("Fabric")));
        let neo = r#"{"components":[{"uid":"net.minecraft","version":"1.21.1"},{"uid":"net.neoforged","version":"21.1.1"}]}"#;
        assert_eq!(parse_mmc_pack(neo).1, Some("NeoForge"));
    }

    #[test]
    fn instance_tag_and_ids() {
        assert_eq!(instance_tag("Prism", "1.20.1", Some("Fabric")), "Prism · 1.20.1 · Fabric");
        assert_eq!(instance_tag("Modrinth", "", None), "Modrinth");
        assert_eq!(slugify("All the Mods 9 (1)"), "all_the_mods_9_1");
        assert!(is_plugin_id("mc_prism_vanilla"));
        assert!(is_plugin_source("curseforge"));
        assert!(!is_plugin_source("steam"));
    }

    #[test]
    fn scans_prism_fixture() {
        let root = std::env::temp_dir().join(format!("kuro-prism-test-{}", std::process::id()));
        let inst = root.join("instances").join("ATM9");
        fs::create_dir_all(inst.join("minecraft").join("mods")).unwrap();
        fs::create_dir_all(root.join("icons")).unwrap();
        fs::create_dir_all(root.join("instances").join("_LAUNCHER_TEMP")).unwrap();
        fs::write(root.join("prismlauncher.cfg"), "[General]\nInstanceDir=instances\n").unwrap();
        fs::write(
            inst.join("instance.cfg"),
            "[General]\nname=All the Mods 9\niconKey=atm\nlastLaunchTime=1700000000000\ntotalTimePlayed=3600\n",
        )
        .unwrap();
        fs::write(
            inst.join("mmc-pack.json"),
            r#"{"components":[{"uid":"net.minecraft","version":"1.20.1"},{"uid":"net.minecraftforge","version":"47.2.0"}]}"#,
        )
        .unwrap();
        fs::write(inst.join("minecraft").join("mods").join("a.jar"), vec![0u8; 1000]).unwrap();
        fs::write(root.join("icons").join("atm.png"), b"png").unwrap();

        let games = scan_prism_dir(&root);
        let _ = fs::remove_dir_all(&root);

        assert_eq!(games.len(), 1);
        let g = &games[0];
        assert_eq!(g.id, "mc_prism_atm9");
        assert_eq!(g.source, "prism");
        assert_eq!(g.name, "All the Mods 9");
        assert_eq!(g.tag, "Prism · 1.20.1 · Forge");
        assert_eq!(g.playtime_minutes, 60);
        assert_eq!(g.last_played, 1_700_000_000);
        assert_eq!(g.size_on_disk, 1000);
        assert!(g.icon_url.ends_with("atm.png"));
        assert_eq!(prism_instance_id(g).as_deref(), Some("ATM9"));
    }

    #[test]
    fn prism_is_optional_and_enabled_by_default() {
        let settings = crate::models::AppSettings::default();
        assert!(settings.enabled_plugins.iter().any(|id| id == PLUGIN_PRISM));

        let enabled = list_plugins(&settings.enabled_plugins);
        assert!(enabled.iter().find(|p| p.id == PLUGIN_PRISM).unwrap().enabled);

        let disabled = list_plugins(&[]);
        assert!(!disabled.iter().find(|p| p.id == PLUGIN_PRISM).unwrap().enabled);
    }

    #[test]
    fn plugin_support_matrix() {
        let list = list_plugins(&[]);
        let prism = list.iter().find(|p| p.id == PLUGIN_PRISM).unwrap();
        let cf = list.iter().find(|p| p.id == PLUGIN_CURSEFORGE).unwrap();
        assert_eq!(prism.platforms, vec!["windows", "macos", "linux"]);
        assert_eq!(cf.platforms, vec!["windows"]);
        assert!(!prism.enabled && !cf.enabled);
        if cfg!(any(target_os = "linux", target_os = "macos")) {
            assert!(prism.supported);
            assert!(!cf.supported);
        }
    }
}
