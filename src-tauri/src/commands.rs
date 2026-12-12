use sha1::Digest;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use sysinfo::Disks;
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use serde::Deserialize;
use std::time::{SystemTime, UNIX_EPOCH};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_autostart::ManagerExt as AutostartManagerExt;

use crate::capture;
use crate::discord_rpc;
use crate::epic_local::{
    detect_epic_data_path, epic_known_process_names, find_epic_direct_launch,
    get_epic_game_details, is_ignored_epic_helper_process, scan_epic_games,
};
use crate::launchers_local::{
    curated_external_artwork, get_external_game_details, is_external_launcher_source,
    is_ignored_launcher_helper, known_external_process_names, launch_external_launcher_game,
    scan_other_launcher_games, scan_other_launcher_games_without_prism,
};
use crate::models::{
    AppSettings, BoostSettings, BoostStatus, CacheCleanResult, CaptureItem, CaptureSettings,
    CustomGame, DevicePlaytimeAnalytics, DiscordRpcStatus, Game, GameAchievementsSummary, GameDiscordRpcProfile,
    GameDetails, PlaySession, PlaytimeAnalytics, PreferencesPayload,
    ProfileCustomization, ReplayStatus, ShareLinkResult, SteamSocialData,
};
use crate::optimizer;
use crate::proc_scan::{is_java_process, ProcSnapshot};
use crate::overlay::{self, OverlayToastPayload};
use crate::steam_api::{
    fetch_auto_steam_social, fetch_game_achievements, fetch_game_details, fetch_hd_backdrop,
    fetch_steam_app_names,
};
use crate::steam_local::{
    detect_active_steam_account, detect_running_steam_appid, detect_steam_path,
    read_local_playtime, read_steam_log_appids, scan_steam_games, scan_uninstalled_steam_games_local,
};
use crate::storage::{load_settings, save_settings_to_disk};
use crate::watcher;

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn today_ymd() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

fn normalize_win_path(p: &str) -> String {
    p.replace('/', "\\").trim().to_ascii_lowercase()
}

/// Resolve the main executable declared by a macOS application bundle.
///
/// Enumerating every file in Contents/MacOS is not reliable: bundles may ship
/// helper processes, crash handlers, and other binaries. CFBundleExecutable is
/// the authoritative process name. plutil reads both XML and binary Info.plists.
#[cfg(target_os = "macos")]
fn macos_app_executable(app_path: &Path) -> Option<(String, PathBuf)> {
    static CACHE: OnceLock<
        Mutex<HashMap<String, (Option<SystemTime>, Option<(String, PathBuf)>)>>,
    > = OnceLock::new();

    let resolved_app_path = fs::canonicalize(app_path).unwrap_or_else(|_| app_path.to_path_buf());
    let info_plist = resolved_app_path.join("Contents").join("Info.plist");
    let modified = fs::metadata(&info_plist).and_then(|meta| meta.modified()).ok();
    let cache_key = resolved_app_path.to_string_lossy().into_owned();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));

    if let Ok(entries) = cache.lock() {
        if let Some((cached_modified, cached_executable)) = entries.get(&cache_key) {
            if *cached_modified == modified {
                return cached_executable.clone();
            }
        }
    }

    let executable = Command::new("/usr/bin/plutil")
        .args(["-extract", "CFBundleExecutable", "raw", "-o", "-"])
        .arg(&info_plist)
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map(|name| name.trim().to_string())
        .filter(|name| {
            !name.is_empty()
                && Path::new(name).components().count() == 1
                && !name.contains('/')
                && !name.contains('\\')
        })
        .and_then(|name| {
            let executable_path = resolved_app_path
                .join("Contents")
                .join("MacOS")
                .join(&name);
            fs::canonicalize(executable_path)
                .ok()
                .filter(|path| path.is_file())
                .map(|path| (name.to_ascii_lowercase(), path))
        });

    if let Ok(mut entries) = cache.lock() {
        entries.insert(cache_key, (modified, executable.clone()));
    }
    executable
}

/// Normalize a custom-game import once and persist the true process executable.
/// The bundle remains the launch target; process_path is the canonical binary
/// that sysinfo should report while the game is running.
#[cfg(target_os = "macos")]
fn resolve_custom_game_import_path(value: &str) -> Result<(String, Option<String>), String> {
    let selected_path = Path::new(value);
    let canonical_path = fs::canonicalize(selected_path)
        .map_err(|error| format!("Impossible de résoudre le chemin du jeu : {error}"))?;

    let is_app_bundle = canonical_path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.eq_ignore_ascii_case("app"))
        .unwrap_or(false);

    if is_app_bundle {
        if !canonical_path.is_dir() {
            return Err("Le bundle .app sélectionné n'est pas un dossier valide.".to_string());
        }
        let (_, executable_path) = macos_app_executable(&canonical_path)
            .ok_or_else(|| {
                "Bundle .app invalide : CFBundleExecutable est absent ou son exécutable est introuvable dans Contents/MacOS.".to_string()
            })?;
        return Ok((
            canonical_path.to_string_lossy().into_owned(),
            Some(executable_path.to_string_lossy().into_owned()),
        ));
    }

    let process_path = canonical_path
        .is_file()
        .then(|| canonical_path.to_string_lossy().into_owned());
    Ok((canonical_path.to_string_lossy().into_owned(), process_path))
}

fn debug_log_path(app: &AppHandle) -> Option<PathBuf> {
    let dir = app.path().app_local_data_dir().ok()?;
    fs::create_dir_all(&dir).ok()?;
    Some(dir.join("debug.log"))
}

/// Appends one UI debug line to `debug.log` (truncated once it passes 1 MB).
#[tauri::command]
pub fn debug_log(app: AppHandle, line: String) {
    use std::io::Write;
    let Some(path) = debug_log_path(&app) else {
        return;
    };
    if fs::metadata(&path).map(|m| m.len() > 1_048_576).unwrap_or(false) {
        let _ = fs::remove_file(&path);
    }
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{line}");
    }
}

#[tauri::command]
pub fn get_debug_log_path(app: AppHandle) -> Option<String> {
    debug_log_path(&app).map(|p| p.to_string_lossy().to_string())
}

#[tauri::command]
pub fn reset_local_playtime_data(app: AppHandle) -> Result<String, String> {
    let mut settings = load_settings(&app);
    let count = settings.tracked_sessions.len();
    settings.tracked_sessions.clear();
    settings.game_daily_playtime.clear();
    settings.game_last_played.clear();
    save_settings_to_disk(&app, &settings)?;
    let _ = app.emit("playtime-updated", ());
    Ok(format!("Données locales réinitialisées ({count} session(s) supprimée(s))."))
}

#[tauri::command]
pub fn get_platform_info() -> crate::platform::PlatformInfo {
    crate::platform::platform_info()
}

#[tauri::command]
pub fn get_autostart_enabled(app: AppHandle) -> Result<bool, String> {
    app.autolaunch()
        .is_enabled()
        .map_err(|error| format!("Impossible de lire le démarrage automatique : {error}"))
}

#[tauri::command]
pub fn set_autostart_enabled(app: AppHandle, enabled: bool) -> Result<bool, String> {
    let manager = app.autolaunch();
    if enabled {
        manager
            .enable()
            .map_err(|error| format!("Impossible d'activer le démarrage automatique : {error}"))?;
    } else {
        manager
            .disable()
            .map_err(|error| format!("Impossible de désactiver le démarrage automatique : {error}"))?;
    }

    manager
        .is_enabled()
        .map_err(|error| format!("Impossible de vérifier le démarrage automatique : {error}"))
}

#[tauri::command]
pub fn get_steam_path() -> Option<String> {
    detect_steam_path().map(|p| p.to_string_lossy().to_string())
}

#[tauri::command]
pub fn get_epic_path() -> Option<String> {
    detect_epic_data_path().map(|p| p.to_string_lossy().to_string())
}

#[derive(serde::Serialize)]
pub struct LauncherDiagnostics {
    report: crate::diagnostics::DiagnosticsReport,
    text: String,
}

fn collect_diagnostics() -> LauncherDiagnostics {
    let mut games = scan_steam_games();
    games.extend(scan_epic_games());
    games.extend(scan_other_launcher_games());
    let report = crate::diagnostics::build_report(&games);
    let text = crate::diagnostics::render_text(&report);
    LauncherDiagnostics { report, text }
}

#[tauri::command]
pub fn get_launcher_diagnostics() -> LauncherDiagnostics { collect_diagnostics() }

#[tauri::command]
pub fn export_launcher_diagnostics(path: String) -> Result<(), String> {
    fs::write(&path, collect_diagnostics().text).map_err(|e| e.to_string())
}

fn normalize_game_title(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn is_shared_lifetime_total(game_id: &str, source: Option<&str>) -> bool {
    game_id.parse::<u32>().is_ok()
        || game_id.starts_with("playnite_")
        || source.map(|value| {
            value.eq_ignore_ascii_case("steam") || value.eq_ignore_ascii_case("playnite")
        }).unwrap_or(false)
}


fn infer_custom_game_install_dir(exe_path: &str) -> Option<String> {
    let path = Path::new(exe_path);
    if path.extension().and_then(|ext| ext.to_str()).map(|ext| ext.eq_ignore_ascii_case("app")).unwrap_or(false) {
        return Some(path.to_string_lossy().to_string());
    }
    path.parent().map(|parent| parent.to_string_lossy().to_string())
}

fn directory_size_bytes(path: &Path) -> u64 {
    let Ok(metadata) = fs::symlink_metadata(path) else { return 0; };
    if metadata.file_type().is_symlink() { return 0; }
    if metadata.is_file() { return metadata.len(); }
    if !metadata.is_dir() { return 0; }
    let Ok(entries) = fs::read_dir(path) else { return 0; };
    entries.flatten().fold(0u64, |total, entry| {
        total.saturating_add(directory_size_bytes(&entry.path()))
    })
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct StorageDiskSummary {
    pub name: String,
    pub mount_point: String,
    pub file_system: String,
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub available_bytes: u64,
    pub games_bytes: u64,
    pub other_bytes: u64,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct StorageOverview {
    pub disks: Vec<StorageDiskSummary>,
    pub total_games_bytes: u64,
}

#[tauri::command]
pub fn get_storage_overview(app: AppHandle) -> StorageOverview {
    let games = get_games(app);
    let mut disks = Disks::new_with_refreshed_list();
    disks.refresh(true);
    let mut summaries: Vec<StorageDiskSummary> = disks.list().iter().map(|disk| {
        let total = disk.total_space();
        let available = disk.available_space().min(total);
        StorageDiskSummary {
            name: disk.name().to_string_lossy().to_string(),
            mount_point: disk.mount_point().to_string_lossy().to_string(),
            file_system: disk.file_system().to_string_lossy().to_string(),
            total_bytes: total,
            used_bytes: total.saturating_sub(available),
            available_bytes: available,
            games_bytes: 0,
            other_bytes: 0,
        }
    }).collect();

    for game in &games {
        let inferred_parent = game.exe_path.as_deref()
            .and_then(|path| Path::new(path).parent())
            .map(|path| path.to_string_lossy().to_string());
        let install_path = game.install_dir.as_deref().or(inferred_parent.as_deref()).unwrap_or_default();
        if install_path.is_empty() { continue; }
        let path = Path::new(install_path);
        if !path.exists() { continue; }
        let bytes = if game.size_on_disk > 0 { game.size_on_disk } else { directory_size_bytes(path) };
        if let Some((index, _)) = summaries.iter().enumerate()
            .filter(|(_, disk)| path.starts_with(Path::new(&disk.mount_point)))
            .max_by_key(|(_, disk)| disk.mount_point.len())
        {
            summaries[index].games_bytes = summaries[index].games_bytes.saturating_add(bytes);
        }
    }
    for disk in &mut summaries {
        disk.games_bytes = disk.games_bytes.min(disk.used_bytes);
        disk.other_bytes = disk.used_bytes.saturating_sub(disk.games_bytes);
    }
    let total_games_bytes = summaries.iter().map(|disk| disk.games_bytes).sum();
    StorageOverview { disks: summaries, total_games_bytes }
}

#[tauri::command]
pub fn get_uninstalled_steam_games(app: AppHandle) -> Vec<Game> {
    let settings = load_settings(&app);
    let favorites: HashSet<String> = settings.favorites.into_iter().collect();
    let installed_ids: HashSet<String> = scan_steam_games()
        .into_iter()
        .map(|game| game.id)
        .collect();

    let mut games = scan_uninstalled_steam_games_local(&installed_ids);
    for game in &mut games {
        game.is_favorite = favorites.contains(&game.id);
        game.cover_url = crate::thumbs::cached_or_queue(
            &app,
            &game.cover_url,
            crate::thumbs::COVER_WIDTH,
        );
        game.icon_url = crate::thumbs::cached_or_queue(
            &app,
            &game.icon_url,
            crate::thumbs::ICON_WIDTH,
        );
    }
    games.sort_by(|a, b| {
        b.last_played
            .cmp(&a.last_played)
            .then_with(|| b.playtime_minutes.cmp(&a.playtime_minutes))
            .then_with(|| a.name.cmp(&b.name))
    });
    games
}

#[tauri::command]
pub fn install_steam_game(appid: String) -> Result<(), String> {
    let clean = appid.trim();
    if clean.is_empty() || !clean.chars().all(|c| c.is_ascii_digit()) {
        return Err("AppID Steam invalide.".to_string());
    }
    crate::platform::open_uri(&format!("steam://install/{clean}"))
        .map_err(|error| format!("Impossible d'ouvrir l'installation Steam : {error}"))
}

#[tauri::command]
pub fn get_plugins(app: AppHandle) -> Vec<crate::plugins::PluginInfo> {
    let settings = load_settings(&app);
    crate::plugins::list_plugins(&settings.enabled_plugins)
}

#[tauri::command]
pub fn set_plugin_enabled(
    app: AppHandle,
    id: String,
    enabled: bool,
) -> Result<Vec<crate::plugins::PluginInfo>, String> {
    if !crate::plugins::is_known_plugin(&id) {
        return Err("Unknown launcher plugin.".to_string());
    }
    let mut settings = load_settings(&app);
    let status = crate::plugins::list_plugins(&settings.enabled_plugins)
        .into_iter()
        .find(|plugin| plugin.id == id)
        .ok_or_else(|| "Launcher plugin not found.".to_string())?;
    if !status.supported {
        return Err("This launcher plugin is not supported on this platform.".to_string());
    }
    if enabled {
        if !settings.enabled_plugins.iter().any(|current| current == &id) {
            settings.enabled_plugins.push(id);
        }
    } else {
        settings.enabled_plugins.retain(|current| current != &id);
    }
    settings.plugins_initialized = true;
    save_settings_to_disk(&app, &settings)?;
    Ok(crate::plugins::list_plugins(&settings.enabled_plugins))
}

#[tauri::command]
pub fn get_games(app: AppHandle) -> Vec<Game> {
    let settings = load_settings(&app);
    let fav_set: HashSet<String> = settings.favorites.into_iter().collect();

    let mut games = scan_steam_games();
    let mut seen_ids: HashSet<String> = games.iter().map(|g| g.id.clone()).collect();
    let mut title_index: HashMap<String, usize> = HashMap::new();
    for (idx, g) in games.iter().enumerate() {
        let key = normalize_game_title(&g.name);
        if !key.is_empty() {
            title_index.entry(key).or_insert(idx);
        }
    }

    let plugin_games = crate::plugins::scan_plugin_games(&settings.enabled_plugins);
    let other_games = scan_other_launcher_games_without_prism();
    for g in scan_epic_games().into_iter()
        .chain(other_games)
        .chain(plugin_games)
    {
        if !seen_ids.insert(g.id.clone()) {
            continue;
        }
        let title_key = normalize_game_title(&g.name);
        let is_minecraft_instance = matches!(g.source.as_str(), "prism" | "multimc" | "atlauncher");
        if !is_minecraft_instance {
            if let Some(&existing_idx) = title_index.get(&title_key) {
                let existing = &games[existing_idx];
                // Replace only if the existing entry lacks cover art while the new one has valid art
                let existing_has_art = !existing.cover_url.is_empty() || !existing.hero_url.is_empty();
                let new_has_art = !g.cover_url.is_empty() || !g.hero_url.is_empty();
                if !existing_has_art && new_has_art {
                    games[existing_idx] = g;
                }
                continue;
            }
            if !title_key.is_empty() {
                title_index.insert(title_key, games.len());
            }
        }
        // Minecraft launcher instances are distinct playable profiles, even when
        // their display names match the base Minecraft entry or another instance.
        games.push(g);
    }
    let steam_path_opt = detect_steam_path();
    let playtime_map = match (&steam_path_opt, detect_active_steam_account()) {
        (Some(path), Some(acc)) => read_local_playtime(path, acc.account_id),
        _ => HashMap::new(),
    };

    let cutoff_14d_ymd = (chrono::Local::now() - chrono::Duration::days(14))
        .format("%Y-%m-%d")
        .to_string();

    for custom in settings.custom_games {
        let install_dir = custom.install_dir.clone().or_else(|| infer_custom_game_install_dir(&custom.exe_path));
        let size_on_disk = install_dir.as_deref().map(|p| directory_size_bytes(Path::new(p))).unwrap_or(0);
        let hero_url = custom.hero_url.unwrap_or_default();
        let logo_url = custom.logo_url.unwrap_or_default();
        let cover_url = custom.cover_url.unwrap_or_default();
        // Capture the source before moving the stable custom-game ID into Game.
        let is_playnite_import = custom.id.starts_with("playnite_");
        games.push(Game {
            id: custom.id,
            appid: None,
            name: custom.name,
            // Playnite imports keep their stable Playnite UUID so totals can be
            // deduplicated across PCs just like account-synchronized Steam totals.
            source: if is_playnite_import { "playnite".to_string() } else { "local".to_string() },
            size_on_disk,
            last_played: custom.last_played,
            playtime_minutes: custom.playtime_minutes,
            playtime_2weeks_minutes: 0,
            exe_path: Some(custom.exe_path),
            install_dir,
            hero_url: hero_url.clone(),
            logo_url,
            cover_url: cover_url.clone(),
            icon_url: cover_url,
            is_favorite: false,
            tag: "Local".to_string(),
        });
    }

    for g in &mut games {
        g.is_favorite = fav_set.contains(&g.id);
        // Library lists only need small art; swap in cached thumbnails (generated in the background)
        g.cover_url = crate::thumbs::cached_or_queue(&app, &g.cover_url, crate::thumbs::COVER_WIDTH);
        g.icon_url = crate::thumbs::cached_or_queue(&app, &g.icon_url, crate::thumbs::ICON_WIDTH);

        if g.source == "steam" {
            if let Some(pt) = playtime_map.get(&g.id) {
                g.playtime_minutes = pt.playtime_minutes;
                if pt.last_played > g.last_played {
                    g.last_played = pt.last_played;
                }
            }
        }

        if let Some(&tracked_last) = settings.game_last_played.get(&g.id) {
            if tracked_last > g.last_played {
                g.last_played = tracked_last;
            }
        }

        // Steam's localconfig is the cumulative lifetime counter for this installation.
        // Dated sessions feed recent-period charts and must not be added on top of it.
        // Non-Steam launchers have no equivalent local lifetime counter, so use this
        // computer's own session-derived minutes as their cumulative fallback.
        if g.source != "steam" && g.source != "playnite" {
            let tracked_total: u64 = settings.tracked_sessions.iter()
                .filter(|session| session.session_id.starts_with("gl_")
                    && session.game_id == g.id)
                .map(|session| session.duration_mins as u64)
                .sum();
            if tracked_total > g.playtime_minutes {
                g.playtime_minutes = tracked_total;
            }
        }

        // Every recent-period value comes from Game Launcher watcher sessions,
        // never from Steam's 14-day counter or Steam process logs.
        g.playtime_2weeks_minutes = settings.tracked_sessions.iter()
            .filter(|session| session.session_id.starts_with("gl_")
                && session.game_id == g.id
                && session.date.as_str() >= cutoff_14d_ymd.as_str())
            .map(|session| session.duration_mins as u64)
            .sum();

        if let Some(custom_hero) = settings.custom_heroes.get(&g.id) {
            if !custom_hero.trim().is_empty() {
                g.hero_url = custom_hero.clone();
            }
        }
    }

    games.sort_by(|a, b| {
        b.last_played
            .cmp(&a.last_played)
            .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
    });

    let top_played_id = games
        .iter()
        .filter(|g| g.playtime_minutes > 0)
        .max_by_key(|g| g.playtime_minutes)
        .or_else(|| games.iter().filter(|g| g.last_played > 0).max_by_key(|g| g.last_played))
        .map(|g| g.id.clone());

    for g in &mut games {
        if Some(g.id.as_str()) == top_played_id.as_deref() {
            g.tag = "Le plus joué".to_string();
        } else if g.source == "epic" {
            g.tag = "Epic".to_string();
        } else if g.source == "riot" {
            g.tag = "Riot".to_string();
        } else if g.source == "battlenet" {
            g.tag = "Battle.net".to_string();
        } else if g.source == "ubisoft" {
            g.tag = "Ubisoft".to_string();
        } else if g.source == "ea" {
            g.tag = "EA".to_string();
        } else if g.source == "gog" {
            g.tag = "GOG".to_string();
        } else if g.source == "xbox" {
            g.tag = "Xbox".to_string();
        } else if g.source == "local" {
            g.tag = "Local".to_string();
        } else if g.last_played > 0 {
            g.tag = "Récent".to_string();
        } else {
            g.tag = "Installé".to_string();
        }
    }

    games
}

fn trigger_launch_boost_if_enabled(
    settings: &AppSettings,
    game_id: &str,
    game_label: String,
    exe_path: Option<String>,
) {
    let override_profile = settings.game_boost_profiles.get(game_id).map(|s| s.as_str());
    if let Some(effective) =
        optimizer::resolve_effective_boost_settings(&settings.boost, override_profile)
    {
        std::thread::spawn(move || {
            let _ = optimizer::activate_boost_for_launch(
                &effective,
                &game_label,
                exe_path.as_deref(),
            );
        });
    }
}

#[tauri::command]
pub fn launch_game(
    app: AppHandle,
    id: String,
    source: String,
    exe_path: Option<String>,
) -> Result<(), String> {
    let mut settings = load_settings(&app);
    let custom_args = settings
        .game_launch_args
        .get(&id)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    if matches!(source.as_str(), "curseforge" | "modrinth") {
        let game = crate::plugins::scan_plugin_games(&settings.enabled_plugins)
            .into_iter()
            .find(|game| game.id == id && game.source == source)
            .ok_or_else(|| "This Minecraft launcher instance is not enabled or no longer exists.".to_string())?;
        trigger_launch_boost_if_enabled(&settings, &id, game.name.clone(), None);
        crate::plugins::launch_plugin_game(&game)?;
        settings.game_last_played.insert(id, now_unix());
        let entry = settings.activity_log.entry(today_ymd()).or_insert(0);
        *entry = entry.saturating_add(1);
        save_settings_to_disk(&app, &settings)?;
        return Ok(());
    }

    if source == "steam" {
        trigger_launch_boost_if_enabled(&settings, &id, format!("Jeu {id}"), exe_path.clone());
        let uri = if let Some(ref args) = custom_args {
            format!("steam://run/{id}//{}/", args.replace(' ', "%20"))
        } else {
            format!("steam://rungameid/{id}")
        };
        crate::platform::open_uri(&uri)
            .map_err(|e| format!("Impossible de lancer Steam ({uri}): {e}"))?;
        settings.game_last_played.insert(id, now_unix());
        let entry = settings.activity_log.entry(today_ymd()).or_insert(0);
        *entry = entry.saturating_add(1);
        let _ = save_settings_to_disk(&app, &settings);
        return Ok(());
    }

    if source == "epic" {
        let epic_games = scan_epic_games();
        let gname = epic_games
            .iter()
            .find(|g| g.id == id)
            .map(|g| g.name.clone())
            .unwrap_or_else(|| id.clone());

        if let Some((exe, dir, mut args)) = find_epic_direct_launch(&id) {
            trigger_launch_boost_if_enabled(
                &settings,
                &id,
                gname,
                Some(exe.to_string_lossy().to_string()),
            );
            if let Some(ref extra) = custom_args {
                for tok in extra.split_whitespace() {
                    args.push(tok.to_string());
                }
            }
            let mut cmd = Command::new(&exe);
            cmd.args(&args).current_dir(&dir);
            cmd.spawn()
                .map_err(|e| format!("Impossible de lancer {}: {e}", exe.display()))?;
        } else {
            trigger_launch_boost_if_enabled(&settings, &id, gname, exe_path.clone());
            let launch_id = epic_games
                .into_iter()
                .find(|g| g.id == id)
                .and_then(|g| g.appid)
                .unwrap_or_else(|| id.strip_prefix("epic_").unwrap_or(&id).to_string());
            // Native Epic Launcher records carry namespace:item:app ids;
            // Heroic/Legendary records keep the bare app name.
            #[cfg(target_os = "linux")]
            let uri = if launch_id.contains(':') {
                crate::epic_local::epic_launch_uri(&launch_id)
            } else {
                crate::heroic_local::heroic_launch_uri("legendary", &launch_id)
            };
            #[cfg(not(target_os = "linux"))]
            let uri = crate::epic_local::epic_launch_uri(&launch_id);
            crate::platform::open_uri(&uri)
                .map_err(|e| format!("Impossible de lancer Epic Games ({uri}): {e}"))?;
        }
        settings.game_last_played.insert(id, now_unix());
        let entry = settings.activity_log.entry(today_ymd()).or_insert(0);
        *entry = entry.saturating_add(1);
        let _ = save_settings_to_disk(&app, &settings);
        return Ok(());
    }

    if is_external_launcher_source(&source) {
        let found = scan_other_launcher_games()
            .into_iter()
            .find(|g| g.id == id);
        let gname = found
            .as_ref()
            .map(|g| g.name.clone())
            .unwrap_or_else(|| id.clone());
        let resolved_exe = exe_path.clone().or_else(|| found.and_then(|g| g.exe_path));
        trigger_launch_boost_if_enabled(&settings, &id, gname, resolved_exe.clone());
        launch_external_launcher_game(
            &id,
            &source,
            resolved_exe.as_deref(),
            custom_args.as_deref(),
        )?;
        settings.game_last_played.insert(id, now_unix());
        let entry = settings.activity_log.entry(today_ymd()).or_insert(0);
        *entry = entry.saturating_add(1);
        let _ = save_settings_to_disk(&app, &settings);
        return Ok(());
    }

    let path_str = exe_path.ok_or_else(|| "Chemin du jeu manquant".to_string())?;
    let path = Path::new(&path_str);
    if !path.exists() {
        return Err(format!("Exécutable introuvable: {path_str}"));
    }

    let custom_name = settings
        .custom_games
        .iter()
        .find(|g| g.id == id)
        .map(|g| g.name.clone())
        .unwrap_or_else(|| id.clone());
    trigger_launch_boost_if_enabled(&settings, &id, custom_name, Some(path_str.clone()));

    // Linux: Windows executables go through umu-run (Proton) or plain wine
    #[cfg(target_os = "linux")]
    let mut cmd = if path_str.to_ascii_lowercase().ends_with(".exe") {
        let runner = if Command::new("umu-run")
            .arg("--help")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok()
        {
            "umu-run"
        } else {
            "wine"
        };
        let mut c = Command::new(runner);
        c.arg(path);
        c
    } else {
        Command::new(path)
    };
    // macOS application bundles are directories, not executable files. Launch
    // them through LaunchServices ("open -a") instead of spawning the .app path.
    #[cfg(target_os = "macos")]
    let is_app_bundle = path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.eq_ignore_ascii_case("app"))
        .unwrap_or(false);

    #[cfg(target_os = "macos")]
    let mut cmd = if is_app_bundle {
        let mut command = Command::new("open");
        command.arg("-a").arg(path);
        if let Some(ref extra) = custom_args {
            command.arg("--args").args(extra.split_whitespace());
        }
        command
    } else {
        Command::new(path)
    };

    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    let mut cmd = Command::new(path);

    let working_dir = settings.custom_games.iter()
        .find(|g| g.id == id)
        .and_then(|g| g.working_dir.as_deref())
        .filter(|dir| Path::new(dir).is_dir())
        .map(PathBuf::from)
        .or_else(|| path.parent().map(PathBuf::from));
    if let Some(dir) = working_dir {
        cmd.current_dir(dir);
    }
    if let Some(ref extra) = custom_args {
        #[cfg(target_os = "macos")]
        if !is_app_bundle {
            cmd.args(extra.split_whitespace());
        }
        #[cfg(not(target_os = "macos"))]
        cmd.args(extra.split_whitespace());
    }
    cmd.spawn()
        .map_err(|e| format!("Impossible de lancer {path_str}: {e}"))?;

    if let Some(custom) = settings.custom_games.iter_mut().find(|g| g.id == id) {
        custom.last_played = now_unix();
    }
    let key = today_ymd();
    let entry = settings.activity_log.entry(key).or_insert(0);
    *entry = entry.saturating_add(1);
    let _ = save_settings_to_disk(&app, &settings);

    Ok(())
}

const IGNORED_UTILITY_APPIDS: &[&str] = &[
    "431960",  // Wallpaper Engine
    "250820",  // SteamVR
    "388080",  // Borderless Gaming
    "993090",  // Lossless Scaling
    "228980",  // Steamworks Common Redistributables
    "1009850", // Proton Experimental
    "1493710", // Proton Experimental
    "1070560", // Steam Linux Runtime
    "1391110", // Steam Linux Runtime
];

fn process_command_matches_prism_instance(command: &[std::ffi::OsString], instance_dir: &str) -> bool {
    let game_dir = command.iter().enumerate().find_map(|(index, arg)| {
        let value = arg.to_string_lossy();
        if value == "--gameDir" {
            command.get(index + 1).map(|next| next.to_string_lossy().into_owned())
        } else {
            value.strip_prefix("--gameDir=").map(str::to_string)
        }
    });
    let Some(game_dir) = game_dir else {
        return false;
    };

    let normalize = |raw: &str| {
        let path = Path::new(raw);
        let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let value = canonical.to_string_lossy().replace('\\', "/");
        if cfg!(target_os = "windows") { value.to_ascii_lowercase() } else { value }
    };
    let root = normalize(instance_dir).trim_end_matches('/').to_string();
    let game = normalize(&game_dir).trim_end_matches('/').to_string();
    game == root || game.starts_with(&format!("{root}/"))
}

pub fn collect_running_games_and_pids(app: &AppHandle) -> (Vec<String>, Vec<u32>) {
    #[cfg(target_os = "macos")]
    let mut settings = load_settings(app);
    #[cfg(not(target_os = "macos"))]
    let settings = load_settings(app);
    #[cfg(target_os = "macos")]
    {
        let mut settings_changed = false;
        for game in &mut settings.custom_games {
            let needs_resolution = game.process_path.as_deref()
                .map(|path| !Path::new(path).is_file())
                .unwrap_or(true);
            if needs_resolution && Path::new(&game.exe_path).exists() {
                if let Ok((launch_path, process_path)) = resolve_custom_game_import_path(&game.exe_path) {
                    if game.exe_path != launch_path {
                        game.exe_path = launch_path;
                        settings_changed = true;
                    }
                    if game.process_path != process_path {
                        game.process_path = process_path;
                        settings_changed = true;
                    }
                }
            } else if let Some(path) = game.process_path.as_deref() {
                if let Ok(canonical) = fs::canonicalize(path) {
                    let canonical = canonical.to_string_lossy().into_owned();
                    if path != canonical {
                        game.process_path = Some(canonical);
                        settings_changed = true;
                    }
                }
            }
        }
        if settings_changed {
            let _ = save_settings_to_disk(app, &settings);
        }
    }

    let steam_games = scan_steam_games();
    let epic_games = scan_epic_games();
    let other_games = scan_other_launcher_games();

    let mut running_ids = HashSet::new();
    let mut matched_pids: HashSet<u32> = HashSet::new();

    if let Some(running_appid) = detect_running_steam_appid() {
        if !IGNORED_UTILITY_APPIDS.contains(&running_appid.as_str())
            && steam_games.iter().any(|g| g.id == running_appid)
        {
            running_ids.insert(running_appid);
        }
    }

    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_exe(UpdateKind::OnlyIfNotSet)
            .with_cmd(UpdateKind::Always),
    );

    let steam_dirs: Vec<(String, String)> = steam_games
        .iter()
        .filter(|g| !IGNORED_UTILITY_APPIDS.contains(&g.id.as_str()))
        .filter_map(|g| {
            g.install_dir.as_ref().map(|dir| {
                (
                    g.id.clone(),
                    format!("{}\\", normalize_win_path(dir).trim_end_matches('\\')),
                )
            })
        })
        .collect();

    let epic_targets: Vec<(
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        &'static [&'static str],
    )> = epic_games
        .iter()
        .map(|g| {
            let dir_prefix = g
                .install_dir
                .as_ref()
                .map(|dir| format!("{}\\", normalize_win_path(dir).trim_end_matches('\\')));
            let exe_norm = g.exe_path.as_ref().map(|p| normalize_win_path(p));
            let exe_fname = g
                .exe_path
                .as_ref()
                .and_then(|p| Path::new(p).file_name())
                .map(|n| n.to_string_lossy().to_ascii_lowercase());
            let known = epic_known_process_names(&g.name);
            (g.id.clone(), dir_prefix, exe_norm, exe_fname, known)
        })
        .collect();

    let other_targets: Vec<(
        String,
        Option<String>,
        Option<String>,
        &'static [&'static str],
    )> = other_games
        .iter()
        .map(|g| {
            let dir_prefix = g
                .install_dir
                .as_ref()
                .map(|dir| format!("{}\\", normalize_win_path(dir).trim_end_matches('\\')));
            let exe_norm = if g.source == "riot" || g.source == "battlenet" {
                None
            } else {
                g.exe_path.as_ref().map(|p| normalize_win_path(p))
            };
            let known = known_external_process_names(&g.id, &g.name);
            (g.id.clone(), dir_prefix, exe_norm, known)
        })
        .collect();

    let local_exes: Vec<(String, String, Option<String>)> = settings
        .custom_games
        .iter()
        .map(|cg| {
            let norm = normalize_win_path(&cg.exe_path);
            let fname = Path::new(&cg.exe_path)
                .file_name()
                .map(|n| n.to_string_lossy().to_ascii_lowercase());
            (cg.id.clone(), norm, fname)
        })
        .collect();

    // Each macOS custom import stores the canonical main executable separately
    // from its .app launch bundle, so this lookup requires no plist parsing.
    #[cfg(target_os = "macos")]
    let local_app_executables: Vec<(String, String, PathBuf)> = settings
        .custom_games
        .iter()
        .filter_map(|game| {
            let process_path = game.process_path.as_deref()?;
            let path = PathBuf::from(process_path);
            let canonical_path = fs::canonicalize(&path).unwrap_or(path);
            let name = canonical_path.file_name()?.to_string_lossy().to_ascii_lowercase();
            Some((game.id.clone(), name, canonical_path))
        })
        .collect();

    let steam_ids: HashSet<&str> = steam_games.iter().map(|g| g.id.as_str()).collect();
    let mut proc_entries: Vec<(u32, PathBuf)> = Vec::new();
    let mut process_cmdlines: Vec<(u32, Vec<std::ffi::OsString>)> = Vec::new();
    for (pid, proc_info) in sys.processes() {
        let pid_u32 = pid.as_u32();
        process_cmdlines.push((pid_u32, proc_info.cmd().to_vec()));
        if let Some(exe) = proc_info.exe() {
            proc_entries.push((pid_u32, exe.to_path_buf()));
        }
        // Linux: Proton/Wine games run under a wine preloader; recover the real .exe and Steam app id
        if let Some(hint) = crate::platform::wine_exe_hint(pid_u32) {
            proc_entries.push((pid_u32, hint));
        }
        if let Some(app_id) = crate::platform::steam_app_id_of(pid_u32) {
            if !IGNORED_UTILITY_APPIDS.contains(&app_id.as_str()) && steam_ids.contains(app_id.as_str()) {
                running_ids.insert(app_id);
                matched_pids.insert(pid_u32);
            }
        }
    }

    // Prism: match Java by executable, cwd OR any argument that references the
    // instance root. This does not depend on --gameDir being visible on macOS.
    let process_snapshot = ProcSnapshot::capture();
    // Optional CurseForge and Modrinth instances are Java processes whose command
    // line or working directory points into the corresponding instance directory.
    for game in crate::plugins::scan_plugin_games(&settings.enabled_plugins)
        .into_iter()
        .filter(|game| matches!(game.source.as_str(), "curseforge" | "modrinth"))
    {
        let pids = crate::plugins::plugin_game_pids(&game, &process_snapshot);
        if !pids.is_empty() {
            running_ids.insert(game.id.clone());
            matched_pids.extend(pids);
        }
    }
    for game in other_games.iter().filter(|game| game.source == "prism") {
        if let Some(instance_dir) = game.install_dir.as_deref() {
            for pid in process_snapshot.pids_referencing_dir(Path::new(instance_dir), is_java_process) {
                running_ids.insert(game.id.clone());
                matched_pids.insert(pid);
            }
        }
    }

    for (pid_u32, exe) in &proc_entries {
        let pid_u32 = *pid_u32;
        let proc_path = normalize_win_path(&exe.to_string_lossy());
        let proc_name = exe
            .file_name()
            .map(|n| n.to_string_lossy().to_ascii_lowercase());

        for (id, dir_prefix) in &steam_dirs {
            if proc_path.starts_with(dir_prefix) {
                running_ids.insert(id.clone());
                matched_pids.insert(pid_u32);
            }
        }

        let is_epic_helper = proc_name
            .as_deref()
            .map(is_ignored_epic_helper_process)
            .unwrap_or(false);
        if !is_epic_helper {
            for (id, dir_prefix, exe_norm, exe_fname, known_names) in &epic_targets {
                let by_dir = dir_prefix
                    .as_ref()
                    .map(|p| proc_path.starts_with(p))
                    .unwrap_or(false);
                let by_exe = exe_norm
                    .as_ref()
                    .map(|p| proc_path == *p)
                    .unwrap_or(false);
                let by_fname = exe_fname.is_some() && *exe_fname == proc_name;
                let by_known = proc_name
                    .as_deref()
                    .map(|pn| known_names.contains(&pn))
                    .unwrap_or(false);
                if by_dir || by_exe || by_fname || by_known {
                    running_ids.insert(id.clone());
                    matched_pids.insert(pid_u32);
                }
            }
        }

        let is_other_helper = proc_name
            .as_deref()
            .map(is_ignored_launcher_helper)
            .unwrap_or(false);
        if !is_other_helper {
            for (id, dir_prefix, exe_norm, known_names) in &other_targets {
                let by_dir = dir_prefix
                    .as_ref()
                    .map(|p| proc_path.starts_with(p))
                    .unwrap_or(false);
                let by_exe = exe_norm
                    .as_ref()
                    .map(|p| proc_path == *p)
                    .unwrap_or(false);
                let by_known = proc_name
                    .as_deref()
                    .map(|pn| known_names.contains(&pn))
                    .unwrap_or(false);
                if by_dir || by_exe || by_known {
                    running_ids.insert(id.clone());
                    matched_pids.insert(pid_u32);
                }
            }
        }

        for (id, norm_exe, fname) in &local_exes {
            if proc_path == *norm_exe || (fname.is_some() && *fname == proc_name) {
                running_ids.insert(id.clone());
                matched_pids.insert(pid_u32);
            }
        }
    }

    // Match .app games by their declared main executable, including processes
    // whose executable path is unavailable to sysinfo on macOS.
    #[cfg(target_os = "macos")]
    for (pid, proc_info) in sys.processes() {
        let process_name = proc_info.name().to_string_lossy().trim().to_ascii_lowercase();
        let process_path = proc_info.exe().and_then(|path| fs::canonicalize(path).ok());

        for (id, expected_name, expected_path) in &local_app_executables {
            let by_path = process_path.as_ref() == Some(expected_path);
            // Only fall back to the process name when sysinfo cannot provide a path
            // and this executable name is unique among the configured .app bundles.
            let name_is_unique = local_app_executables
                .iter()
                .filter(|(_, name, _)| name == expected_name)
                .count() == 1;
            let by_name = process_path.is_none()
                && name_is_unique
                && process_name == *expected_name;
            if by_path || by_name {
                running_ids.insert(id.clone());
                matched_pids.insert(pid.as_u32());
            }
        }
    }

    (running_ids.into_iter().collect(), matched_pids.into_iter().collect())
}

#[tauri::command]
pub fn get_running_games(app: AppHandle) -> Vec<String> {
    collect_running_games_and_pids(&app).0
}

#[tauri::command]
pub fn stop_game(
    app: AppHandle,
    id: String,
    source: String,
    exe_path: Option<String>,
) -> Result<(), String> {
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
    );

    let mut target_pids: Vec<u32> = Vec::new();

    if source == "steam" {
        let steam_games = scan_steam_games();
        let dir_prefix = steam_games
            .into_iter()
            .find(|g| g.id == id)
            .and_then(|g| g.install_dir)
            .map(|dir| format!("{}\\", normalize_win_path(&dir).trim_end_matches('\\')))
            .ok_or_else(|| "Dossier d'installation Steam introuvable".to_string())?;

        for (pid, proc_info) in sys.processes() {
            let Some(exe) = proc_info.exe() else {
                continue;
            };
            let proc_path = normalize_win_path(&exe.to_string_lossy());
            if proc_path.starts_with(&dir_prefix) {
                target_pids.push(pid.as_u32());
            }
        }
    } else if source == "epic" {
        let epic_game = scan_epic_games()
            .into_iter()
            .find(|g| g.id == id)
            .ok_or_else(|| "Jeu Epic Games introuvable".to_string())?;
        let dir_prefix = epic_game
            .install_dir
            .as_ref()
            .map(|dir| format!("{}\\", normalize_win_path(dir).trim_end_matches('\\')));
        let resolved_exe = exe_path.or(epic_game.exe_path);
        let norm_exe = resolved_exe.as_ref().map(|p| normalize_win_path(p));
        let exe_fname = resolved_exe
            .as_ref()
            .and_then(|p| Path::new(p).file_name())
            .map(|n| n.to_string_lossy().to_ascii_lowercase());
        let known_names = epic_known_process_names(&epic_game.name);

        for (pid, proc_info) in sys.processes() {
            let Some(exe) = proc_info.exe() else {
                continue;
            };
            let proc_path = normalize_win_path(&exe.to_string_lossy());
            let proc_name = exe
                .file_name()
                .map(|n| n.to_string_lossy().to_ascii_lowercase());
            if proc_name
                .as_deref()
                .map(is_ignored_epic_helper_process)
                .unwrap_or(false)
            {
                continue;
            }
            let by_dir = dir_prefix
                .as_ref()
                .map(|p| proc_path.starts_with(p))
                .unwrap_or(false);
            let by_exe = norm_exe
                .as_ref()
                .map(|p| proc_path == *p)
                .unwrap_or(false);
            let by_fname = exe_fname.is_some() && exe_fname == proc_name;
            let by_known = proc_name
                .as_deref()
                .map(|pn| known_names.contains(&pn))
                .unwrap_or(false);
            if by_dir || by_exe || by_fname || by_known {
                target_pids.push(pid.as_u32());
            }
        }
    } else if matches!(source.as_str(), "curseforge" | "modrinth") {
        let game = crate::plugins::scan_plugin_games(&load_settings(&app).enabled_plugins)
            .into_iter()
            .find(|game| game.id == id && game.source == source)
            .ok_or_else(|| "Minecraft launcher instance not found.".to_string())?;
        let snapshot = ProcSnapshot::capture();
        target_pids.extend(crate::plugins::plugin_game_pids(&game, &snapshot));
    } else if is_external_launcher_source(&source) {
        let target_game = scan_other_launcher_games()
            .into_iter()
            .find(|g| g.id == id)
            .ok_or_else(|| "Jeu introuvable".to_string())?;
        let dir_prefix = target_game
            .install_dir
            .as_ref()
            .map(|dir| format!("{}\\", normalize_win_path(dir).trim_end_matches('\\')));
        let known_names = known_external_process_names(&target_game.id, &target_game.name);
        let exe_norm = if target_game.source == "riot" || target_game.source == "battlenet" {
            None
        } else {
            exe_path
                .or(target_game.exe_path)
                .map(|p| normalize_win_path(&p))
        };

        for (pid, proc_info) in sys.processes() {
            let Some(exe) = proc_info.exe() else {
                continue;
            };
            let proc_path = normalize_win_path(&exe.to_string_lossy());
            let proc_name = exe
                .file_name()
                .map(|n| n.to_string_lossy().to_ascii_lowercase());
            if proc_name
                .as_deref()
                .map(is_ignored_launcher_helper)
                .unwrap_or(false)
            {
                continue;
            }
            let by_dir = dir_prefix
                .as_ref()
                .map(|p| proc_path.starts_with(p))
                .unwrap_or(false);
            let by_exe = exe_norm
                .as_ref()
                .map(|p| proc_path == *p)
                .unwrap_or(false);
            let by_known = proc_name
                .as_deref()
                .map(|pn| known_names.contains(&pn))
                .unwrap_or(false);
            if by_dir || by_exe || by_known {
                target_pids.push(pid.as_u32());
            }
        }
    } else {
        let settings = load_settings(&app);
        let resolved_exe = exe_path.or_else(|| {
            settings
                .custom_games
                .iter()
                .find(|g| g.id == id)
                .map(|g| g.exe_path.clone())
        });
        let path_str = resolved_exe.ok_or_else(|| "Chemin du jeu introuvable".to_string())?;
        let norm_exe = normalize_win_path(&path_str);
        let fname = Path::new(&path_str)
            .file_name()
            .map(|n| n.to_string_lossy().to_ascii_lowercase());
        #[cfg(target_os = "macos")]
        let app_executable = settings.custom_games.iter()
            .find(|game| game.id == id)
            .and_then(|game| game.process_path.as_deref())
            .and_then(|path| fs::canonicalize(path).ok())
            .map(|path| {
                let name = path.file_name()
                    .map(|value| value.to_string_lossy().to_ascii_lowercase())
                    .unwrap_or_default();
                (name, path)
            })
            .or_else(|| {
                Path::new(&path_str)
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .filter(|ext| ext.eq_ignore_ascii_case("app"))
                    .and_then(|_| macos_app_executable(Path::new(&path_str)))
            });
        #[cfg(target_os = "macos")]
        let app_executable_name_is_unique = app_executable
            .as_ref()
            .map(|(expected_name, _)| {
                settings.custom_games.iter()
                    .filter_map(|game| game.process_path.as_deref())
                    .filter_map(|path| Path::new(path).file_name())
                    .filter(|name| name.to_string_lossy().eq_ignore_ascii_case(expected_name))
                    .count() == 1
            })
            .unwrap_or(false);

        for (pid, proc_info) in sys.processes() {
            let process_executable = proc_info.exe();
            let process_path = process_executable
                .map(|exe| normalize_win_path(&exe.to_string_lossy()));
            #[cfg(target_os = "macos")]
            let process_name = proc_info.name().to_string_lossy().trim().to_ascii_lowercase();
            // Derive the basename before path normalization: on macOS, backslashes
            // are not native separators and Path::file_name would otherwise fail.
            let process_file_name = process_executable
                .and_then(|exe| exe.file_name())
                .map(|name| name.to_string_lossy().to_ascii_lowercase());
            let by_executable = process_path.as_deref() == Some(norm_exe.as_str())
                || (fname.is_some() && fname == process_file_name);
            #[cfg(target_os = "macos")]
            let by_app_executable = app_executable
                .as_ref()
                .map(|(expected_name, expected_path)| {
                    let canonical_process_path = process_executable
                        .and_then(|path| fs::canonicalize(path).ok());
                    let by_path = canonical_process_path.as_ref() == Some(expected_path);
                    let by_name = canonical_process_path.is_none()
                        && app_executable_name_is_unique
                        && process_name == *expected_name;
                    by_path || by_name
                })
                .unwrap_or(false);
            #[cfg(not(target_os = "macos"))]
            let by_app_executable = false;

            if by_executable || by_app_executable {
                target_pids.push(pid.as_u32());
            }
        }
    }

    if target_pids.is_empty() {
        return Err("Aucun processus actif détecté pour ce jeu".to_string());
    }

    let mut killed_any = false;
    for pid in target_pids {
        #[cfg(target_os = "windows")]
        let killed_via_taskkill = {
            let mut cmd = Command::new("taskkill");
            cmd.args(["/PID", &pid.to_string(), "/T", "/F"]);
            crate::platform::no_window(&mut cmd);
            matches!(cmd.status(), Ok(s) if s.success())
        };
        #[cfg(not(target_os = "windows"))]
        let killed_via_taskkill = false;

        if killed_via_taskkill {
            killed_any = true;
        } else if let Some(p) = sys.process(sysinfo::Pid::from_u32(pid)) {
            if p.kill() {
                killed_any = true;
            }
        }
    }

    if killed_any {
        Ok(())
    } else {
        Err("Impossible d'arrêter le processus du jeu".to_string())
    }
}

#[tauri::command]
pub fn update_preferences(
    app: AppHandle,
    preferences: PreferencesPayload,
) -> Result<AppSettings, String> {
    let mut settings = load_settings(&app);
    settings.accent_palette = preferences.accent_palette;
    settings.show_friends = preferences.show_friends;
    settings.show_favorites_bar = preferences.show_favorites_bar;
    settings.show_profile_pill = preferences.show_profile_pill;
    settings.show_hero_teaser = preferences.show_hero_teaser;
    settings.right_list_count = preferences.right_list_count.clamp(4, 16);
    settings.glass_intensity = preferences.glass_intensity;
    settings.hero_vignette = preferences.hero_vignette;
    settings.hero_shuffle_images = preferences.hero_shuffle_images;
    settings.reduced_motion = preferences.reduced_motion;
    settings.default_sort = preferences.default_sort;
    settings.hide_unplayed_quick = preferences.hide_unplayed_quick;
    settings.minimize_on_launch = preferences.minimize_on_launch;
    settings.process_poll_secs = preferences.process_poll_secs.clamp(2, 15);
    settings.language = match preferences.language.trim().to_ascii_lowercase().as_str() {
        "en" | "es" | "de" | "fr" | "pl" => preferences.language.trim().to_ascii_lowercase(),
        _ => "fr".to_string(),
    };
    save_settings_to_disk(&app, &settings)?;
    Ok(settings)
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct CloudSyncSettingsPayload {
    pub sync_mode: String,
    pub supabase_url: String,
    pub supabase_anon_key: String,
    pub device_name: String,
}

#[tauri::command]
pub fn update_cloud_sync_settings(
    app: AppHandle,
    config: CloudSyncSettingsPayload,
) -> Result<AppSettings, String> {
    let mode = config.sync_mode.trim();
    if !matches!(mode, "local" | "custom") {
        return Err("Mode de synchronisation invalide".to_string());
    }

    let url = config.supabase_url.trim().trim_end_matches('/').to_string();
    let key = config.supabase_anon_key.trim().to_string();
    if mode == "custom" {
        let parsed = reqwest::Url::parse(&url)
            .map_err(|_| "URL Supabase invalide".to_string())?;
        if parsed.scheme() != "https"
            && parsed.host_str() != Some("localhost")
            && parsed.host_str() != Some("127.0.0.1")
        {
            return Err("Utilisez une URL HTTPS (sauf pour un serveur local)".to_string());
        }
        if key.is_empty() || key.len() > 4096 {
            return Err("La clé publique Supabase est requise".to_string());
        }
    }

    if config.device_name.trim().is_empty() || config.device_name.trim().len() > 80 {
        return Err("Le nom de cet appareil doit contenir entre 1 et 80 caractères".to_string());
    }

    let mut settings = load_settings(&app);
    settings.sync_mode = mode.to_string();
    settings.supabase_url = url;
    settings.supabase_anon_key = key;
    settings.device_name = config.device_name.trim().to_string();
    save_settings_to_disk(&app, &settings)?;
    Ok(settings)
}

#[tauri::command]
pub async fn test_supabase_connection(url: String, anon_key: String) -> Result<String, String> {
    let base = url.trim().trim_end_matches('/');
    let parsed = reqwest::Url::parse(base).map_err(|_| "URL Supabase invalide".to_string())?;
    if parsed.scheme() != "https"
        && parsed.host_str() != Some("localhost")
        && parsed.host_str() != Some("127.0.0.1")
    {
        return Err("L'URL doit utiliser HTTPS".to_string());
    }
    if anon_key.trim().is_empty() {
        return Err("La clé publique est vide".to_string());
    }

    let response = reqwest::Client::new()
        .get(format!("{base}/auth/v1/settings"))
        .header("apikey", anon_key.trim())
        .send()
        .await
        .map_err(|e| format!("Connexion impossible : {e}"))?;
    if response.status().is_success() {
        Ok("Connexion au serveur Supabase réussie".to_string())
    } else {
        Err(format!("Supabase a répondu avec le statut HTTP {}", response.status()))
    }
}

#[tauri::command]
pub fn update_profile_customization(
    app: AppHandle,
    profile: ProfileCustomization,
) -> Result<AppSettings, String> {
    let mut settings = load_settings(&app);
    let clean_mode = match profile.status_mode.trim() {
        "online" | "busy" | "away" | "offline" => profile.status_mode.trim().to_string(),
        _ => "auto".to_string(),
    };
    let clean_ring = match profile.accent_ring.trim() {
        "white" | "emerald" | "sky" | "amber" | "violet" => profile.accent_ring.trim().to_string(),
        _ => "none".to_string(),
    };
    settings.profile_custom = ProfileCustomization {
        display_name: profile.display_name.trim().to_string(),
        avatar_path: profile.avatar_path.trim().to_string(),
        banner_path: profile.banner_path.trim().to_string(),
        status_mode: clean_mode,
        status_text: profile.status_text.trim().to_string(),
        accent_ring: clean_ring,
    };
    save_settings_to_disk(&app, &settings)?;
    Ok(settings)
}

#[tauri::command]
pub fn reset_custom_heroes(app: AppHandle) -> Result<AppSettings, String> {
    let mut settings = load_settings(&app);
    settings.custom_heroes.clear();
    save_settings_to_disk(&app, &settings)?;
    Ok(settings)
}

#[tauri::command]
pub fn open_app_data_folder(app: AppHandle) -> Result<(), String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Dossier introuvable: {e}"))?;
    let _ = fs::create_dir_all(&dir);
    crate::platform::open_folder(&dir)
}

#[tauri::command]
pub fn uninstall_app(app: AppHandle) -> Result<(), String> {
    capture::stop_replay_buffer_process();
    discord_rpc::disconnect_discord_rpc();
    let _ = optimizer::restore_after_game();

    if let Ok(dir) = app.path().app_data_dir() {
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(target_os = "windows")]
    {
        let uninstall_roots = [
            (winreg::enums::HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
            (winreg::enums::HKEY_LOCAL_MACHINE, r"Software\Microsoft\Windows\CurrentVersion\Uninstall"),
        ];
        for (hive, subkey) in uninstall_roots {
            if let Ok(root) = winreg::RegKey::predef(hive).open_subkey(subkey) {
                for key_name in root.enum_keys().flatten() {
                    if let Ok(entry) = root.open_subkey(&key_name) {
                        let display_name: String = entry.get_value("DisplayName").unwrap_or_default();
                        if display_name.eq_ignore_ascii_case("Game Launcher")
                            || display_name.eq_ignore_ascii_case("game-launcher")
                            || display_name.eq_ignore_ascii_case("Kuro")
                            || display_name.eq_ignore_ascii_case("steam-launcher")
                        {
                            let uninstall_cmd: String =
                                entry.get_value("UninstallString").unwrap_or_default();
                            if !uninstall_cmd.trim().is_empty() {
                                let mut cmd = Command::new("cmd");
                                cmd.args(["/C", &uninstall_cmd]);
                                crate::platform::no_window(&mut cmd);
                                let _ = cmd.spawn();
                                app.exit(0);
                                return Ok(());
                            }
                        }
                    }
                }
            }
        }

        if let Ok(exe_path) = std::env::current_exe() {
            let exe_str = exe_path.to_string_lossy().replace('"', "");
            let script = format!("timeout /t 2 /nobreak >nul & del /f /q \"{exe_str}\"");
            let mut cmd = Command::new("cmd");
            cmd.args(["/C", &script]);
            crate::platform::no_window(&mut cmd);
            let _ = cmd.spawn();
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        if let Ok(exe_path) = std::env::current_exe() {
            #[cfg(target_os = "macos")]
            {
                // Remove legacy Kuro.app bundle if running from *.app/Contents/MacOS/*
                if let Some(app_bundle) = exe_path
                    .parent()
                    .and_then(|p| p.parent())
                    .and_then(|p| p.parent())
                    .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("app"))
                {
                    let _ = fs::remove_dir_all(app_bundle);
                } else {
                    let _ = fs::remove_file(exe_path);
                }
            }
            #[cfg(not(target_os = "macos"))]
            {
                let _ = fs::remove_file(exe_path);
            }
        }
    }

    app.exit(0);
    Ok(())
}

#[tauri::command]
pub fn get_settings(app: AppHandle) -> AppSettings {
    load_settings(&app)
}

#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    steam_api_key: String,
    steam_id: String,
) -> Result<AppSettings, String> {
    let mut settings = load_settings(&app);
    settings.steam_api_key = steam_api_key.trim().to_string();
    settings.steam_id = steam_id.trim().to_string();
    save_settings_to_disk(&app, &settings)?;
    Ok(settings)
}

#[tauri::command]
pub fn toggle_favorite(app: AppHandle, game_id: String) -> Result<Vec<String>, String> {
    let mut settings = load_settings(&app);
    if let Some(pos) = settings.favorites.iter().position(|id| id == &game_id) {
        settings.favorites.remove(pos);
    } else {
        settings.favorites.push(game_id);
    }
    save_settings_to_disk(&app, &settings)?;
    Ok(settings.favorites)
}

#[tauri::command]
pub fn add_custom_game(
    app: AppHandle,
    name: String,
    exe_path: String,
    hero_url: Option<String>,
    cover_url: Option<String>,
    igdb_metadata: Option<crate::igdb::IgdbGame>,
    logo_url: Option<String>,
    install_dir: Option<String>,
) -> Result<CustomGame, String> {
    let clean_name = name.trim().to_string();
    let clean_exe = exe_path.trim().to_string();
    if clean_name.is_empty() || clean_exe.is_empty() {
        return Err("Le nom et le chemin du jeu sont requis".to_string());
    }
    if !Path::new(&clean_exe).exists() {
        return Err("Le fichier ou dossier du jeu sélectionné n'existe pas".to_string());
    }

    #[cfg(target_os = "macos")]
    let (clean_exe, process_path) = resolve_custom_game_import_path(&clean_exe)?;
    #[cfg(not(target_os = "macos"))]
    let process_path: Option<String> = None;

    let id = format!("local_{}", now_unix());
    let custom = CustomGame {
        id,
        name: clean_name,
        exe_path: clean_exe,
        install_dir: install_dir.map(|value| value.trim().to_string()).filter(|value| !value.is_empty()),
        process_path,
        logo_url: logo_url.map(|value| value.trim().to_string()).filter(|value| !value.is_empty()),
        hero_url: hero_url.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
            .or_else(|| igdb_metadata.as_ref().and_then(|metadata| metadata.artwork_urls.first().cloned())),
        cover_url: cover_url.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
            .or_else(|| igdb_metadata.as_ref().and_then(|metadata| metadata.cover_url.clone())),
        last_played: 0,
        playtime_minutes: 0,
        launch_args: None,
        working_dir: None,
        igdb_id: igdb_metadata.as_ref().map(|metadata| metadata.id),
        igdb_summary: igdb_metadata.as_ref().and_then(|metadata| metadata.summary.clone()),
        igdb_first_release_date: igdb_metadata.as_ref().and_then(|metadata| metadata.first_release_date),
        igdb_genres: igdb_metadata.as_ref().map(|metadata| metadata.genres.clone()).unwrap_or_default(),
        igdb_platforms: igdb_metadata.as_ref().map(|metadata| metadata.platforms.clone()).unwrap_or_default(),
        igdb_developers: igdb_metadata.as_ref().map(|metadata| metadata.developers.clone()).unwrap_or_default(),
        igdb_publishers: igdb_metadata.as_ref().map(|metadata| metadata.publishers.clone()).unwrap_or_default(),
        igdb_url: igdb_metadata.as_ref().and_then(|metadata| metadata.url.clone()),
    };

    let mut settings = load_settings(&app);
    settings.custom_games.push(custom.clone());
    save_settings_to_disk(&app, &settings)?;
    Ok(custom)
}


#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlayniteExportPayload { schema_version: u32, source: String, games: Vec<PlayniteExportGame> }

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PlayniteExportGame {
    id: String, name: String, is_custom_game: bool, executable_path: String,
    #[serde(default)] arguments: Option<String>,
    #[serde(default)] working_directory: Option<String>,
    #[serde(default)] cover_path: Option<String>,
    #[serde(default)] background_path: Option<String>,
    #[serde(default)] playtime_seconds: u64,
    #[serde(default)] last_activity: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct PlayniteImportResult {
    pub imported: usize, pub enriched: usize, pub skipped_duplicates: usize,
    pub skipped_invalid: usize, pub already_completed: bool,
}

fn normalized_import_path(value: &str) -> String {
    let trimmed = value.trim();
    #[cfg(target_os = "macos")]
    let normalized = fs::canonicalize(trimmed)
        .map(|path| path.to_string_lossy().into_owned())
        .unwrap_or_else(|_| trimmed.to_string());
    #[cfg(not(target_os = "macos"))]
    let normalized = trimmed.to_string();

    normalized.replace('\\', "/").to_ascii_lowercase()
}

// When a Playnite entry matches a manually-created local custom game, migrate
// its references to Playnite's stable UUID-derived ID so other PCs deduplicate it.
fn migrate_custom_game_id_references(
    settings: &mut crate::models::AppSettings,
    old_id: &str,
    new_id: &str,
) {
    if old_id == new_id { return; }

    for favorite in &mut settings.favorites {
        if favorite == old_id { *favorite = new_id.to_string(); }
    }
    let mut seen = HashSet::new();
    settings.favorites.retain(|favorite| seen.insert(favorite.clone()));

    if let Some(old_count) = settings.activity_log.remove(old_id) {
        let current = settings.activity_log.entry(new_id.to_string()).or_insert(0);
        *current = current.saturating_add(old_count);
    }
    if let Some(old_last) = settings.game_last_played.remove(old_id) {
        let current = settings.game_last_played.entry(new_id.to_string()).or_insert(0);
        *current = (*current).max(old_last);
    }
    if let Some(old_days) = settings.game_daily_playtime.remove(old_id) {
        let target = settings.game_daily_playtime.entry(new_id.to_string()).or_default();
        for (date, minutes) in old_days {
            let current = target.entry(date).or_insert(0);
            *current = current.saturating_add(minutes);
        }
    }

    for session in settings.tracked_sessions.iter_mut().chain(settings.synced_sessions.iter_mut()) {
        if session.game_id == old_id { session.game_id = new_id.to_string(); }
    }

    if let Some(value) = settings.custom_heroes.remove(old_id) {
        settings.custom_heroes.entry(new_id.to_string()).or_insert(value);
    }
    if let Some(value) = settings.game_boost_profiles.remove(old_id) {
        settings.game_boost_profiles.entry(new_id.to_string()).or_insert(value);
    }
    if let Some(value) = settings.game_launch_args.remove(old_id) {
        settings.game_launch_args.entry(new_id.to_string()).or_insert(value);
    }
}

fn copy_playnite_art(value: Option<String>, import_dir: &Path, app_data_dir: &Path, game_id: &str, kind: &str) -> Option<String> {
    let value = value?.trim().to_string();
    if value.is_empty() { return None; }
    if value.starts_with("https://") || value.starts_with("http://") { return Some(value); }
    let source = PathBuf::from(&value);
    let source = if source.is_absolute() { source } else { import_dir.join(source) };
    if !source.is_file() { return None; }
    let extension = source.extension().and_then(|v| v.to_str()).unwrap_or("img");
    let safe_id: String = game_id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(64).collect();
    let target_dir = app_data_dir.join("playnite-import-media");
    fs::create_dir_all(&target_dir).ok()?;
    let target = target_dir.join(format!("{safe_id}_{kind}.{extension}"));
    fs::copy(&source, &target).ok()?;
    Some(target.to_string_lossy().to_string())
}

#[tauri::command]
pub fn import_playnite_custom_games(app: AppHandle, file_path: String) -> Result<PlayniteImportResult, String> {
    let mut settings = load_settings(&app);
    if settings.playnite_import_completed {
        return Ok(PlayniteImportResult { imported: 0, enriched: 0, skipped_duplicates: 0, skipped_invalid: 0, already_completed: true });
    }
    let json_path = PathBuf::from(file_path.trim());
    if !json_path.is_file() { return Err("Fichier d'export Playnite introuvable.".to_string()); }
    let size = fs::metadata(&json_path).map_err(|e| e.to_string())?.len();
    if size > 50 * 1024 * 1024 { return Err("Le fichier d'export dépasse la limite de 50 Mo.".to_string()); }
    let raw = fs::read_to_string(&json_path).map_err(|e| format!("Impossible de lire l'export Playnite: {e}"))?;
    let payload: PlayniteExportPayload = serde_json::from_str(&raw).map_err(|e| format!("Export Playnite invalide: {e}"))?;
    if payload.schema_version != 1 || payload.source != "playnite" { return Err("Format d'export Playnite non pris en charge.".to_string()); }
    if payload.games.len() > 20_000 { return Err("L'export contient trop d'entrées (maximum 20 000).".to_string()); }

    let import_dir = json_path.parent().unwrap_or_else(|| Path::new("."));
    let app_data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    // Only custom_games are eligible for in-place enrichment. The visible library
    // also contains automatically discovered Steam/storefront entries; those must
    // not cause a Playnite custom game to be silently discarded.
    let mut known_paths: HashSet<String> = settings.custom_games.iter()
        .map(|g| normalized_import_path(&g.exe_path))
        .collect();
    let mut known_titles: HashSet<String> = settings.custom_games.iter()
        .map(|g| normalize_game_title(&g.name))
        .filter(|s| !s.is_empty())
        .collect();
    let discovered_library = get_games(app.clone());
    let mut result = PlayniteImportResult { imported: 0, enriched: 0, skipped_duplicates: 0, skipped_invalid: 0, already_completed: false };

    for game in payload.games {
        if !game.is_custom_game || game.name.trim().is_empty() || game.executable_path.trim().is_empty() {
            result.skipped_invalid += 1;
            continue;
        }

        // Playnite exports paths from the source computer. A path can legitimately
        // be absent on this computer (different drive letter or install location).
        // Prefer a same-title local executable/bundle discovered here when possible.
        let raw_exe_path = game.executable_path.trim().to_string();
        let title_key = normalize_game_title(&game.name);
        let matching_discovered = discovered_library.iter().find(|candidate| {
            candidate.source != "playnite"
                && normalize_game_title(&candidate.name) == title_key
                && candidate.exe_path.as_deref().map(|path| Path::new(path).exists()).unwrap_or(false)
        });
        let resolved_exe = if Path::new(&raw_exe_path).exists() {
            raw_exe_path.clone()
        } else if let Some(candidate_path) = matching_discovered.and_then(|candidate| candidate.exe_path.clone()) {
            candidate_path
        } else {
            result.skipped_invalid += 1;
            continue;
        };

        #[cfg(target_os = "macos")]
        let (exe_path, process_path) = match resolve_custom_game_import_path(&resolved_exe) {
            Ok(paths) => paths,
            Err(_) => {
                result.skipped_invalid += 1;
                continue;
            }
        };
        #[cfg(not(target_os = "macos"))]
        let (exe_path, process_path) = (resolved_exe, None);

        let path_key = normalized_import_path(&exe_path);
        let suffix = game.id.trim().replace('-', "");
        let id = format!("playnite_{}", if suffix.is_empty() { now_unix().to_string() } else { suffix });

        // A matching custom game is enriched and promoted to Playnite's stable ID.
        // An automatically discovered game is copied into custom_games so the imported
        // Playnite entry becomes independently launchable/manageable as a local game.
        let existing_custom_index = settings.custom_games.iter().position(|g| g.id == id)
            .or_else(|| settings.custom_games.iter().position(|g| normalized_import_path(&g.exe_path) == path_key))
            .or_else(|| {
                (!title_key.is_empty()).then(|| settings.custom_games.iter().position(|g|
                    normalize_game_title(&g.name) == title_key
                )).flatten()
            });

        let background = copy_playnite_art(game.background_path, import_dir, &app_data_dir, &id, "background");
        let cover = copy_playnite_art(game.cover_path, import_dir, &app_data_dir, &id, "cover");
        let launch_args = game.arguments.clone().filter(|v| !v.trim().is_empty());
        let working_dir = game.working_directory.clone().filter(|v| !v.trim().is_empty());
        let last_played = game.last_activity.as_deref()
            .and_then(|v| chrono::DateTime::parse_from_rfc3339(v).ok())
            .map(|v| v.timestamp().max(0) as u64)
            .unwrap_or(0);
        let minutes = game.playtime_seconds / 60;

        if let Some(index) = existing_custom_index {
            let old_id = settings.custom_games[index].id.clone();
            if old_id != id {
                migrate_custom_game_id_references(&mut settings, &old_id, &id);
                settings.custom_games[index].id = id.clone();
            }
            let existing = &mut settings.custom_games[index];
            let mut changed = old_id != id;
            if existing.exe_path != exe_path {
                existing.exe_path = exe_path.clone();
                changed = true;
            }
            if existing.process_path != process_path {
                existing.process_path = process_path.clone();
                changed = true;
            }
            if existing.install_dir.is_none() {
                existing.install_dir = infer_custom_game_install_dir(&exe_path);
                changed |= existing.install_dir.is_some();
            }
            if existing.hero_url.as_deref().unwrap_or("").is_empty() && background.is_some() {
                existing.hero_url = background;
                changed = true;
            }
            if existing.cover_url.as_deref().unwrap_or("").is_empty() && cover.is_some() {
                existing.cover_url = cover;
                changed = true;
            }
            if minutes > existing.playtime_minutes {
                existing.playtime_minutes = minutes;
                changed = true;
            }
            if last_played > existing.last_played {
                existing.last_played = last_played;
                changed = true;
            }
            if existing.launch_args.as_deref().unwrap_or("").is_empty() && launch_args.is_some() {
                existing.launch_args = launch_args.clone();
                changed = true;
            }
            if existing.working_dir.as_deref().unwrap_or("").is_empty() && working_dir.is_some() {
                existing.working_dir = working_dir.clone();
                changed = true;
            }
            if let Some(args) = launch_args.clone() {
                settings.game_launch_args.entry(id.clone()).or_insert(args);
            }
            if changed { result.enriched += 1; } else { result.skipped_duplicates += 1; }
        } else {
            if let Some(args) = launch_args.clone() {
                settings.game_launch_args.insert(id.clone(), args);
            }
            let install_dir = working_dir.clone().or_else(|| infer_custom_game_install_dir(&exe_path));
            settings.custom_games.push(CustomGame {
                id: id.clone(),
                name: game.name.trim().to_string(),
                exe_path: exe_path.clone(),
                process_path,
                install_dir,
                logo_url: None,
                hero_url: background,
                cover_url: cover,
                last_played,
                playtime_minutes: minutes,
                launch_args,
                working_dir,
                igdb_id: None,
                igdb_summary: None,
                igdb_first_release_date: None,
                igdb_genres: Vec::new(),
                igdb_platforms: Vec::new(),
                igdb_developers: Vec::new(),
                igdb_publishers: Vec::new(),
                igdb_url: None,
            });
            result.imported += 1;
        }
        known_paths.insert(path_key);
        if !title_key.is_empty() { known_titles.insert(title_key); }
    }
    // Keep the one-time action available if some entries could not be imported (for example,
    // because their executable path no longer exists on this machine).
    settings.playnite_import_completed = result.skipped_invalid == 0;
    save_settings_to_disk(&app, &settings)?;
    Ok(result)
}

#[tauri::command]
pub fn set_game_discord_rpc_profile(app: AppHandle, game_id: String, profile: GameDiscordRpcProfile) -> Result<AppSettings, String> {
    let mut settings = load_settings(&app);
    if !settings.custom_games.iter().any(|game| game.id == game_id) { return Err("Jeu local introuvable.".to_string()); }
    if !profile.application_id.trim().is_empty() && (!profile.application_id.trim().chars().all(|c| c.is_ascii_digit()) || profile.application_id.trim().len() < 15) { return Err("Application ID Discord du jeu invalide.".to_string()); }
    for (label, value) in [("large image URL", &profile.large_image_url), ("small image URL", &profile.small_image_url)] {
        let value = value.trim();
        if !value.is_empty() && (!value.starts_with("https://") || value.len() > 2048) { return Err(format!("{label} must be a public HTTPS URL (max 2048 characters).")); }
    }
    for (label, value) in [("details", &profile.details), ("state", &profile.state), ("large image hover text", &profile.large_text), ("small image hover text", &profile.small_text)] {
        if value.chars().count() > 128 { return Err(format!("{label} must be 128 characters or fewer.")); }
    }
    settings.game_discord_rpc_profiles.insert(game_id, profile);
    save_settings_to_disk(&app, &settings)?;
    Ok(settings)
}

#[tauri::command]
pub fn remove_custom_game(app: AppHandle, game_id: String) -> Result<(), String> {
    let mut settings = load_settings(&app);
    settings.custom_games.retain(|g| g.id != game_id);
    settings.game_discord_rpc_profiles.remove(&game_id);
    settings.favorites.retain(|id| id != &game_id);
    save_settings_to_disk(&app, &settings)
}

#[tauri::command]
pub fn set_custom_game_logo(
    app: AppHandle,
    game_id: String,
    logo_url: Option<String>,
) -> Result<(), String> {
    let mut settings = load_settings(&app);
    let game = settings.custom_games.iter_mut()
        .find(|game| game.id == game_id)
        .ok_or_else(|| "Jeu personnalisé introuvable.".to_string())?;

    let clean_logo = logo_url
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());

    if let Some(path) = clean_logo.as_deref() {
        let is_remote = path.starts_with("https://")
            || path.starts_with("http://")
            || path.starts_with("data:");
        if !is_remote && !Path::new(path).is_file() {
            return Err("Le fichier du logo sélectionné est introuvable.".to_string());
        }
    }

    game.logo_url = clean_logo;
    save_settings_to_disk(&app, &settings)
}

#[tauri::command]
pub async fn get_steam_social() -> Result<Option<SteamSocialData>, String> {
    Ok(fetch_auto_steam_social().await)
}

static HD_BACKDROP_CACHE: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();

#[tauri::command]
pub async fn get_hd_backdrop(appid: String) -> Option<String> {
    let key = appid.trim().to_string();
    if key.is_empty() {
        return None;
    }

    let cache = HD_BACKDROP_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(cached) = guard.get(&key) {
            return Some(cached.clone());
        }
    }

    let resolved = if let Some((hero, _)) = curated_external_artwork(&key, &key) {
        Some(hero)
    } else {
        fetch_hd_backdrop(&key).await
    };
    if let Some(ref val) = resolved {
        if let Ok(mut guard) = cache.lock() {
            guard.insert(key, val.clone());
        }
    }
    resolved
}


#[derive(Debug, Clone, serde::Serialize)]
pub struct PrismInstalledMod {
    pub file_name: String,
    pub size_bytes: u64,
    pub title: String,
    pub description: Option<String>,
    pub icon_url: Option<String>,
    pub project_url: Option<String>,
    pub version: Option<String>,
    pub project_id: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct PrismInstanceDetails {
    pub size_on_disk: u64,
    pub minecraft_version: Option<String>,
    pub mod_loader: Option<String>,
    pub mods: Vec<PrismInstalledMod>,
    pub modrinth_matched: usize,
}

fn prism_loader_metadata(instance_dir: &Path) -> (Option<String>, Option<String>) {
    let pack_path = instance_dir.join("mmc-pack.json");
    let Ok(raw) = fs::read_to_string(pack_path) else {
        return (None, None);
    };
    let Ok(json) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return (None, None);
    };
    let mut minecraft = None;
    let mut loader = None;
    if let Some(components) = json.get("components").and_then(|v| v.as_array()) {
        for component in components {
            let uid = component.get("uid").and_then(|v| v.as_str()).unwrap_or("");
            let version = component.get("version")
                .or_else(|| component.get("cachedVersion"))
                .and_then(|v| v.as_str()).unwrap_or("");
            if uid == "net.minecraft" {
                if !version.is_empty() { minecraft = Some(version.to_string()); }
            } else {
                let name = if uid.contains("fabric-loader") { Some("Fabric") }
                    else if uid.contains("neoforge") { Some("NeoForge") }
                    else if uid.contains("forge") { Some("Forge") }
                    else if uid.contains("quilt-loader") { Some("Quilt") }
                    else if uid.contains("liteloader") { Some("LiteLoader") }
                    else { None };
                if let Some(name) = name {
                    loader = Some(if version.is_empty() { name.to_string() } else { format!("{name} {version}") });
                }
            }
        }
    }
    (minecraft, loader)
}

fn prism_mods_dir(instance_dir: &Path) -> PathBuf {
    let game_dir = [instance_dir.join("minecraft"), instance_dir.join(".minecraft")]
        .into_iter().find(|p| p.is_dir()).unwrap_or_else(|| instance_dir.to_path_buf());
    let mods = game_dir.join("mods");
    if mods.is_dir() { mods } else { instance_dir.join("mods") }
}

#[tauri::command]
pub async fn get_prism_instance_details(game_id: String) -> Option<PrismInstanceDetails> {
    let game = scan_other_launcher_games().into_iter()
        .find(|game| game.id == game_id && game.source == "prism")?;
    let instance_dir = PathBuf::from(game.install_dir.as_deref()?);
    if !instance_dir.is_dir() { return None; }

    let (minecraft_version, mod_loader) = prism_loader_metadata(&instance_dir);
    let mods_dir = prism_mods_dir(&instance_dir);
    let mut local_mods: Vec<(String, u64, String)> = Vec::new();
    if let Ok(entries) = fs::read_dir(&mods_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() || !path.extension().and_then(|v| v.to_str())
                .map(|v| v.eq_ignore_ascii_case("jar")).unwrap_or(false) {
                continue;
            }
            let Ok(bytes) = fs::read(&path) else { continue };
            let size = bytes.len() as u64;
            let hash = format!("{:x}", sha1::Sha1::digest(&bytes));
            let file_name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
            local_mods.push((file_name, size, hash));
        }
    }
    local_mods.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));

    let mut version_by_hash: HashMap<String, (String, Option<String>)> = HashMap::new();
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(12))
        .user_agent("GameLauncher/2.0.0 (https://github.com/LeNomade75/game-launcher)")
        .build().ok();

    if let Some(client) = client.as_ref() {
        let hashes: Vec<String> = local_mods.iter().map(|item| item.2.clone()).collect();
        for batch in hashes.chunks(100) {
            if batch.is_empty() { continue; }
            let response = client.post("https://api.modrinth.com/v2/version_files")
                .json(&serde_json::json!({ "hashes": batch, "algorithm": "sha1" }))
                .send().await;
            let Ok(response) = response else { continue };
            if !response.status().is_success() { continue; }
            let Ok(value) = response.json::<serde_json::Value>().await else { continue };
            if let Some(map) = value.as_object() {
                for (hash, version) in map {
                    let Some(project_id) = version.get("project_id").and_then(|v| v.as_str()) else { continue };
                    let version_number = version.get("version_number").and_then(|v| v.as_str()).map(str::to_string);
                    version_by_hash.insert(hash.clone(), (project_id.to_string(), version_number));
                }
            }
        }
    }

    let mut projects: HashMap<String, (String, Option<String>, Option<String>, Option<String>)> = HashMap::new();
    if let Some(client) = client.as_ref() {
        let mut ids: Vec<String> = version_by_hash.values().map(|v| v.0.clone()).collect();
        ids.sort();
        ids.dedup();
        for batch in ids.chunks(100) {
            if let Ok(ids_json) = serde_json::to_string(batch) {
                if let Ok(response) = client.get("https://api.modrinth.com/v2/projects")
                    .query(&[("ids", ids_json)])
                    .send().await {
                    if response.status().is_success() {
                        if let Ok(value) = response.json::<serde_json::Value>().await {
                            if let Some(items) = value.as_array() {
                                for project in items {
                                    let Some(id) = project.get("id").and_then(|v| v.as_str()) else { continue };
                                    let title = project.get("title").and_then(|v| v.as_str()).unwrap_or(id).to_string();
                                    let description = project.get("description").and_then(|v| v.as_str()).map(str::to_string);
                                    let icon = project.get("icon_url").and_then(|v| v.as_str()).map(str::to_string);
                                    let slug = project.get("slug").and_then(|v| v.as_str()).map(str::to_string);
                                    projects.insert(id.to_string(), (title, description, icon, slug));
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let mut mods = Vec::with_capacity(local_mods.len());
    let mut modrinth_matched = 0usize;
    for (file_name, size_bytes, hash) in local_mods {
        let lookup = version_by_hash.get(&hash);
        let project_id = lookup.map(|v| v.0.clone());
        let version = lookup.and_then(|v| v.1.clone());
        let metadata = project_id.as_ref().and_then(|id| projects.get(id));
        if metadata.is_some() { modrinth_matched += 1; }
        let fallback = Path::new(&file_name).file_stem().unwrap_or_default().to_string_lossy().to_string();
        let (title, description, icon_url, project_url) = if let Some((title, description, icon, slug)) = metadata {
            (title.clone(), description.clone(), icon.clone(), slug.as_ref().map(|s| format!("https://modrinth.com/mod/{s}")))
        } else {
            (fallback, None, None, None)
        };
        mods.push(PrismInstalledMod {
            file_name, size_bytes, title, description, icon_url, project_url, version, project_id,
        });
    }

    Some(PrismInstanceDetails {
        size_on_disk: game.size_on_disk,
        minecraft_version,
        mod_loader,
        mods,
        modrinth_matched,
    })
}


static GAME_DETAILS_CACHE: OnceLock<Mutex<HashMap<String, GameDetails>>> = OnceLock::new();

#[tauri::command]
pub async fn get_game_details(app: AppHandle, appid: String) -> Option<GameDetails> {
    let key = appid.trim().to_string();
    if key.is_empty() {
        return None;
    }

    let language = load_settings(&app).language;
    let cache_key = format!("{language}:{key}");
    let cache = GAME_DETAILS_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(cached) = guard.get(&cache_key) {
            return Some(cached.clone());
        }
    }

    let resolved = if let Some(ext) = get_external_game_details(&key, &language) {
        Some(ext)
    } else if key.contains(':') || key.starts_with("epic_") {
        get_epic_game_details(&key)
    } else {
        fetch_game_details(&key).await
    };
    if let Some(ref val) = resolved {
        if let Ok(mut guard) = cache.lock() {
            guard.insert(cache_key, val.clone());
        }
    }
    resolved
}

static ACHIEVEMENTS_CACHE: OnceLock<Mutex<HashMap<String, GameAchievementsSummary>>> =
    OnceLock::new();

#[tauri::command]
pub async fn get_game_achievements(
    app: AppHandle,
    appid: String,
) -> Option<GameAchievementsSummary> {
    let key = appid.trim().to_string();
    if key.is_empty() {
        return None;
    }

    let cache = ACHIEVEMENTS_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(cached) = guard.get(&key) {
            return Some(cached.clone());
        }
    }

    let api_key = load_settings(&app).steam_api_key;
    let resolved = fetch_game_achievements(&key, &api_key).await;
    if let Some(ref val) = resolved {
        if let Ok(mut guard) = cache.lock() {
            guard.insert(key, val.clone());
        }
    }
    resolved
}

#[tauri::command]
pub fn update_discord_settings(
    app: AppHandle,
    enabled: bool,
    client_id: String,
    webhook_url: String,
    show_idle: bool,
    only_selected_games: bool,
    selected_game_ids: Vec<String>,
) -> Result<AppSettings, String> {
    let clean_webhook = webhook_url.trim().to_string();
    if !clean_webhook.is_empty() {
        let parsed = reqwest::Url::parse(&clean_webhook)
            .map_err(|_| "URL Webhook invalide.".to_string())?;
        let valid_host = matches!(
            parsed.host_str(),
            Some("discord.com") | Some("discordapp.com")
        );
        if parsed.scheme() != "https"
            || !valid_host
            || !parsed.path().starts_with("/api/webhooks/")
            || !parsed.username().is_empty()
            || parsed.password().is_some()
        {
            return Err(
                "L'URL Webhook doit être une URL HTTPS Discord valide.".to_string(),
            );
        }
    }

    let clean_client_id = client_id.trim().to_string();
    if !clean_client_id.is_empty()
        && (!clean_client_id.chars().all(|c| c.is_ascii_digit())
            || clean_client_id.len() < 15)
    {
        return Err("Application ID Discord invalide.".to_string());
    }

    let mut settings = load_settings(&app);
    settings.discord_rpc_enabled = enabled;
    settings.discord_client_id = clean_client_id;
    settings.discord_rpc_show_idle = show_idle;
    settings.discord_rpc_only_selected_games = only_selected_games;
    settings.discord_rpc_selected_games = selected_game_ids;
    settings.discord_webhook_url = clean_webhook;
    save_settings_to_disk(&app, &settings)?;

    // Let the background watcher re-apply the correct per-game profile and Application ID.
    // This avoids briefly replacing a custom game's RPC with the global launcher identity.
    discord_rpc::disconnect_discord_rpc();

    Ok(settings)
}

#[tauri::command]
pub fn get_boost_status() -> BoostStatus {
    optimizer::get_boost_status()
}

#[tauri::command]
pub fn update_boost_settings(
    app: AppHandle,
    boost_settings: BoostSettings,
) -> Result<AppSettings, String> {
    let mut settings = load_settings(&app);
    settings.boost = boost_settings;
    save_settings_to_disk(&app, &settings)?;
    Ok(settings)
}

#[tauri::command]
pub fn run_manual_boost(app: AppHandle) -> BoostStatus {
    let settings = load_settings(&app);
    let label = detect_active_game_name(&app).unwrap_or_else(|| "Game Launcher".to_string());
    optimizer::activate_boost_for_launch(&settings.boost, &label, None)
}

#[tauri::command]
pub fn apply_boost_preset(app: AppHandle, preset: String) -> Result<AppSettings, String> {
    let mut settings = load_settings(&app);
    settings.boost = optimizer::preset_to_settings(&preset);
    save_settings_to_disk(&app, &settings)?;
    Ok(settings)
}

#[tauri::command]
pub fn set_game_boost_config(
    app: AppHandle,
    game_id: String,
    profile: String,
    launch_args: String,
) -> Result<AppSettings, String> {
    let mut settings = load_settings(&app);
    let clean_profile = profile.trim().to_ascii_lowercase();
    if clean_profile.is_empty() || clean_profile == "inherit" {
        settings.game_boost_profiles.remove(&game_id);
    } else {
        settings.game_boost_profiles.insert(game_id.clone(), clean_profile);
    }
    let clean_args = launch_args.trim().to_string();
    if clean_args.is_empty() {
        settings.game_launch_args.remove(&game_id);
    } else {
        settings.game_launch_args.insert(game_id, clean_args);
    }
    save_settings_to_disk(&app, &settings)?;
    Ok(settings)
}

#[tauri::command]
pub fn apply_windows_gaming_baseline(app: AppHandle) -> BoostStatus {
    let settings = load_settings(&app);
    optimizer::apply_windows_baseline_tweaks(&settings.boost)
}

#[tauri::command]
pub fn restore_boost() -> BoostStatus {
    optimizer::restore_after_game()
}

#[tauri::command]
pub fn clean_shader_and_temp_cache() -> CacheCleanResult {
    optimizer::clean_shader_and_temp_cache()
}

#[tauri::command]
pub fn get_discord_rpc_status() -> DiscordRpcStatus {
    discord_rpc::get_discord_rpc_status()
}

#[tauri::command]
pub async fn send_capture_to_discord_webhook(
    app: AppHandle,
    path: String,
) -> Result<String, String> {
    capture::send_capture_to_discord_webhook(&app, path).await
}

#[tauri::command]
pub fn set_custom_hero(
    app: AppHandle,
    game_id: String,
    hero_url: String,
) -> Result<AppSettings, String> {
    let mut settings = load_settings(&app);
    let clean = hero_url.trim().to_string();
    if clean.is_empty() {
        settings.custom_heroes.remove(&game_id);
    } else {
        settings.custom_heroes.insert(game_id, clean);
    }
    save_settings_to_disk(&app, &settings)?;
    Ok(settings)
}

#[tauri::command]
pub fn open_game_folder(
    app: AppHandle,
    id: String,
    source: String,
    exe_path: Option<String>,
) -> Result<(), String> {
    let target_dir = if source == "steam" {
        scan_steam_games()
            .into_iter()
            .find(|g| g.id == id)
            .and_then(|g| g.install_dir)
            .ok_or_else(|| "Dossier d'installation Steam introuvable".to_string())?
    } else if source == "epic" {
        let epic_game = scan_epic_games().into_iter().find(|g| g.id == id);
        epic_game
            .as_ref()
            .and_then(|g| g.install_dir.clone())
            .or_else(|| {
                exe_path
                    .as_deref()
                    .or_else(|| epic_game.as_ref().and_then(|g| g.exe_path.as_deref()))
                    .and_then(|p| Path::new(p).parent())
                    .map(|p| p.to_string_lossy().to_string())
            })
            .ok_or_else(|| "Dossier d'installation Epic Games introuvable".to_string())?
    } else {
        let settings = load_settings(&app);
        let resolved_exe = exe_path.or_else(|| {
            settings
                .custom_games
                .into_iter()
                .find(|g| g.id == id)
                .map(|g| g.exe_path)
        });
        let path_str = resolved_exe.ok_or_else(|| "Chemin .exe introuvable".to_string())?;
        Path::new(&path_str)
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .ok_or_else(|| "Dossier parent introuvable".to_string())?
    };

    if !Path::new(&target_dir).exists() {
        return Err(format!("Dossier introuvable: {target_dir}"));
    }

    crate::platform::open_folder(Path::new(&target_dir))?;

    Ok(())
}

#[tauri::command]
pub fn get_replay_status(app: AppHandle) -> ReplayStatus {
    capture::get_replay_status(&app)
}

#[tauri::command]
pub fn start_replay_buffer(app: AppHandle) -> Result<ReplayStatus, String> {
    capture::start_replay_buffer(&app)
}

#[tauri::command]
pub fn stop_replay_buffer(app: AppHandle) -> ReplayStatus {
    capture::stop_replay_buffer(&app)
}

#[tauri::command]
pub fn save_replay_clip(app: AppHandle) -> Result<CaptureItem, String> {
    capture::save_replay_clip(&app)
}

#[tauri::command]
pub fn trim_clip(
    app: AppHandle,
    path: String,
    start_sec: f64,
    end_sec: f64,
) -> Result<CaptureItem, String> {
    capture::trim_clip(&app, path, start_sec, end_sec)
}

#[tauri::command]
pub fn apply_clip_audio_volumes(
    app: AppHandle,
    path: String,
    system_volume: f64,
    microphone_volume: f64,
) -> Result<CaptureItem, String> {
    capture::apply_clip_audio_volumes(&app, path, system_volume, microphone_volume)
}

#[tauri::command]
pub fn take_screenshot(app: AppHandle) -> Result<CaptureItem, String> {
    capture::take_screenshot(&app)
}

#[tauri::command]
pub fn list_captures(app: AppHandle) -> Vec<CaptureItem> {
    capture::list_captures(&app)
}

#[tauri::command]
pub fn delete_capture(app: AppHandle, path: String) -> Result<(), String> {
    capture::delete_capture(&app, path)
}

#[tauri::command]
pub fn open_captures_folder(app: AppHandle) -> Result<(), String> {
    capture::open_captures_folder(&app)
}

#[tauri::command]
pub fn get_microphone_input_level(device_name: String) -> Result<f32, String> {
    #[cfg(target_os = "macos")]
    {
        return crate::macos_capture::microphone_input_level(&device_name);
    }
    #[cfg(target_os = "windows")]
    {
        return capture::microphone_input_level(&device_name);
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = device_name;
        Err("Le vumètre microphone est disponible uniquement sur macOS et Windows.".to_string())
    }
}

#[tauri::command]
pub fn list_audio_devices() -> Vec<String> {
    capture::list_audio_devices()
}

#[tauri::command]
pub fn toggle_pin_capture(app: AppHandle, filename: String) -> Result<bool, String> {
    capture::toggle_pin_capture(&app, filename)
}

#[tauri::command]
pub fn copy_capture_to_clipboard(app: AppHandle, path: String) -> Result<(), String> {
    capture::copy_capture_to_clipboard(&app, path)
}

#[tauri::command]
pub fn compress_for_discord(app: AppHandle, path: String) -> Result<CaptureItem, String> {
    capture::compress_for_discord(&app, path)
}

#[tauri::command]
pub async fn share_clip_link(
    app: AppHandle,
    path: String,
    expire_minutes: u32,
) -> Result<ShareLinkResult, String> {
    capture::share_clip_link(&app, path, expire_minutes).await
}

#[tauri::command]
pub fn get_clip_waveform(app: AppHandle, path: String) -> Result<Vec<f32>, String> {
    capture::get_clip_waveform(&app, path)
}

#[tauri::command]
pub fn capture_clip_frame(
    app: AppHandle,
    path: String,
    time_sec: f64,
) -> Result<CaptureItem, String> {
    capture::capture_clip_frame(&app, path, time_sec)
}

#[tauri::command]
pub fn rename_capture(
    app: AppHandle,
    filename: String,
    title: String,
) -> Result<Option<String>, String> {
    capture::rename_capture(&app, filename, title)
}

#[tauri::command]
pub fn add_timeline_bookmark(app: AppHandle, label: Option<String>) {
    capture::add_timeline_bookmark(&app, label, "bookmark");
}

#[tauri::command]
pub fn get_latest_overlay_toast() -> Option<OverlayToastPayload> {
    overlay::get_latest_overlay_toast()
}

#[tauri::command]
pub fn test_overlay_notification(app: AppHandle) {
    overlay::show_overlay_notification_force(
        &app,
        "autoclip",
        "Auto-Clip · ACE".to_string(),
        "Aperçu de l'overlay en jeu".to_string(),
    );
}

#[tauri::command]
pub fn update_capture_settings(
    app: AppHandle,
    capture_settings: CaptureSettings,
) -> Result<AppSettings, String> {
    let prev = load_settings(&app);
    let was_active = capture::get_replay_status(&app).active;
    let need_restart = was_active
        && (prev.capture.replay_duration != capture_settings.replay_duration
            || prev.capture.fps != capture_settings.fps
            || prev.capture.codec != capture_settings.codec
            || prev.capture.quality != capture_settings.quality
            || prev.capture.resolution != capture_settings.resolution
            || prev.capture.include_cursor != capture_settings.include_cursor
            || prev.capture.custom_captures_dir != capture_settings.custom_captures_dir
            || prev.capture.audio_device != capture_settings.audio_device
            || prev.capture.mic_device != capture_settings.mic_device
            || prev.capture.mic_noise_suppression != capture_settings.mic_noise_suppression);

    capture::sync_global_shortcuts(&app, &capture_settings)?;

    let capture_is_enabled = capture_settings.enabled;
    let mut next = prev;
    next.capture = capture_settings;
    save_settings_to_disk(&app, &next)?;
    capture::enforce_storage_limit(&app);

    if !capture_is_enabled {
        // A disabled master switch must stop an existing buffer immediately.
        capture::stop_replay_buffer_process();
    } else if need_restart {
        capture::stop_replay_buffer_process();
        let _ = capture::start_replay_buffer(&app);
    }

    Ok(next)
}

pub fn detect_active_game_name(app: &AppHandle) -> Option<String> {
    let running = get_running_games(app.clone());
    if let Some(first_id) = running.first() {
        if let Some(name) = get_games(app.clone())
            .into_iter()
            .find(|g| &g.id == first_id)
            .map(|g| g.name)
        {
            return Some(name);
        }
    }
    watcher::detect_active_external_game()
}

#[tauri::command]
pub fn install_cs2_gsi() -> Result<String, String> {
    watcher::install_cs2_gsi_config()
}

#[tauri::command]
pub fn install_dota2_gsi() -> Result<String, String> {
    watcher::install_dota2_gsi_config()
}

fn record_longest_session_by_month(
    sessions: &mut HashMap<String, PlaySession>,
    session: &PlaySession,
) {
    let Some(month) = session.date.get(0..7) else { return; };
    let entry = sessions.entry(month.to_string()).or_insert_with(|| session.clone());
    if session.duration_mins > entry.duration_mins {
        *entry = session.clone();
    }
}

fn parse_session_slot_weekday(date: &str, start_time: &str) -> Option<(usize, usize)> {
    let mut dp = date.trim().split('-');
    let y: i64 = dp.next()?.parse().ok()?;
    let m: i64 = dp.next()?.parse().ok()?;
    let d: i64 = dp.next()?.parse().ok()?;
    let y_adj = y - if m <= 2 { 1 } else { 0 };
    let era = if y_adj >= 0 { y_adj } else { y_adj - 399 } / 400;
    let yoe = y_adj - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let weekday = ((days + 3).rem_euclid(7)) as usize;

    let hh: u32 = start_time.trim().split(':').next()?.parse().ok()?;
    let slot = match hh {
        0..=7 => 0,
        8..=11 => 1,
        12..=17 => 2,
        _ => 3,
    };
    Some((slot, weekday))
}

fn csv_escape(value: &str) -> String {
    format!("\"{}\"", value.replace('"', "\"\""))
}

#[tauri::command]
pub fn export_playtime_csv(app: AppHandle, output_path: String) -> Result<String, String> {
    let output = PathBuf::from(output_path);
    if output.file_name().is_none() {
        return Err("Chemin d'export invalide.".to_string());
    }

    let settings = load_settings(&app);
    let games = get_games(app.clone());
    let names: HashMap<String, String> = games
        .into_iter()
        .map(|game| (game.id, game.name))
        .collect();

    let mut csv = String::from(
        "type,game_id,game_name,date,start_time,duration_minutes,started_at_unix\r\n",
    );

    let mut session_daily = HashMap::<String, HashMap<String, u32>>::new();
    let mut sessions: Vec<_> = settings.tracked_sessions.into_iter()
        .filter(|session| session.session_id.starts_with("gl_") && session.duration_mins > 0)
        .collect();
    sessions.sort_by_key(|session| session.started_at);

    // Export daily totals reconstructed from Game Launcher watcher sessions only.
    for session in &sessions {
        let minutes = session_daily.entry(session.game_id.clone()).or_default()
            .entry(session.date.clone()).or_insert(0);
        *minutes = minutes.saturating_add(session.duration_mins);
    }
    for (game_id, days) in &session_daily {
        let game_name = names.get(game_id).map(String::as_str).unwrap_or("");
        for (date, minutes) in days {
            csv.push_str(&format!(
                "daily,{},{},{},,{},\r\n",
                csv_escape(game_id),
                csv_escape(game_name),
                csv_escape(date),
                minutes
            ));
        }
    }

    for session in sessions {
        if session.duration_mins == 0 {
            continue;
        }
        let game_name = names
            .get(&session.game_id)
            .map(String::as_str)
            .unwrap_or(&session.game_name);
        csv.push_str(&format!(
            "session,{},{},{},{},{},{}\r\n",
            csv_escape(&session.game_id),
            csv_escape(game_name),
            csv_escape(&session.date),
            csv_escape(&session.start_time),
            session.duration_mins,
            session.started_at
        ));
    }

    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Impossible de créer le dossier d'export: {e}"))?;
    }
    fs::write(&output, csv)
        .map_err(|e| format!("Écriture CSV impossible: {e}"))?;
    Ok(output.to_string_lossy().to_string())
}

fn is_placeholder_steam_app_name(name: &str) -> bool {
    let name = name.trim();
    name.is_empty() || name.starts_with("AppID ") || name.starts_with("Jeu ")
}

#[tauri::command]
pub async fn get_playtime_analytics(app: AppHandle) -> PlaytimeAnalytics {
    let mut settings = load_settings(&app);
    let (current_device_id, current_device_name) =
        watcher::local_device_identity(&settings.device_name);

    // One-time cleanup of the previous mixed local/cloud session store.
    if crate::auth::migrate_legacy_session_ownership(
        &mut settings,
        &current_device_id,
        &current_device_name,
    ) {
        let _ = save_settings_to_disk(&app, &settings);
    }

    let games = get_games(app.clone());
    let mut name_lookup: HashMap<String, String> = HashMap::new();

    // Prefer real titles from the installed catalogue, then reuse the persistent
    // AppID cache. Generic labels such as "AppID 730" are never considered resolved.
    for game in &games {
        if !is_placeholder_steam_app_name(&game.name) {
            name_lookup.insert(game.id.clone(), game.name.clone());
        }
    }
    for (appid, name) in &settings.steam_app_name_cache {
        if !is_placeholder_steam_app_name(name) {
            name_lookup.entry(appid.clone()).or_insert_with(|| name.clone());
        }
    }

    // Resolve every Steam ID present in any device's data, not just this PC's Steam
    // logs/localconfig. This gives remote-only snapshots a proper game title as well.
    let mut candidate_appids = HashSet::<String>::new();
    for game in &games {
        if game.id.parse::<u32>().is_ok() { candidate_appids.insert(game.id.clone()); }
    }
    for session in settings.tracked_sessions.iter().chain(settings.synced_sessions.iter()) {
        if session.game_id.parse::<u32>().is_ok() {
            candidate_appids.insert(session.game_id.clone());
        }
    }
    for stat in &settings.synced_game_stats {
        if stat.game_id.parse::<u32>().is_ok() {
            candidate_appids.insert(stat.game_id.clone());
        }
    }

    let steam_path = detect_steam_path();
    if let Some(path) = steam_path.as_ref() {
        candidate_appids.extend(read_steam_log_appids(path));
        if let Some(account) = detect_active_steam_account() {
            candidate_appids.extend(read_local_playtime(path, account.account_id).keys().cloned());
        }
    }

    let mut unresolved: Vec<String> = candidate_appids.into_iter()
        .filter(|appid| !name_lookup.contains_key(appid))
        .collect();
    unresolved.sort();
    if !unresolved.is_empty() {
        let fetched = fetch_steam_app_names(&unresolved).await;
        if !fetched.is_empty() {
            name_lookup.extend(fetched.clone());

            // Persist only the lookup cache. Reload first so a watcher/settings write
            // occurring during the HTTP request is not overwritten by this command.
            let mut latest_settings = load_settings(&app);
            latest_settings.steam_app_name_cache.extend(fetched);
            let _ = save_settings_to_disk(&app, &latest_settings);
        }
    }

    let mut devices: HashMap<String, DevicePlaytimeAnalytics> = HashMap::new();

    // Local sessions and cloud-cached sessions are intentionally different collections.
    // The local PC is authoritative for tracked_sessions; all other device IDs are pulled.
    for mut session in settings.tracked_sessions.iter()
        .chain(settings.synced_sessions.iter())
        .filter(|session| session.session_id.starts_with("gl_"))
        .cloned()
    {
        if session.duration_mins == 0 { continue; }
        if session.device_id.trim().is_empty() {
            session.device_id = current_device_id.clone();
        }
        if session.device_name.trim().is_empty() {
            session.device_name = if session.device_id == current_device_id {
                current_device_name.clone()
            } else {
                session.device_id.clone()
            };
        }
        if let Some(name) = name_lookup.get(&session.game_id) {
            if is_placeholder_steam_app_name(&session.game_name) {
                session.game_name = name.clone();
            }
        }

        let device = devices.entry(session.device_id.clone())
            .or_insert_with(|| DevicePlaytimeAnalytics {
                device_id: session.device_id.clone(),
                device_name: session.device_name.clone(),
                ..Default::default()
            });
        if !session.device_name.trim().is_empty() {
            device.device_name = session.device_name.clone();
        }
        device.total_sessions += 1;
        let session_count = device.daily_session_counts
            .entry(session.date.clone()).or_insert(0);
        *session_count = session_count.saturating_add(1);

        let metadata = device.game_metadata.entry(session.game_id.clone()).or_default();
        let name = session.game_name.trim();
        if !name.is_empty() && (metadata.game_name.is_empty()
            || metadata.game_name.starts_with("Jeu ")
            || metadata.game_name.starts_with("AppID ")) {
            metadata.game_name = name.to_string();
        }
        if metadata.source.is_empty() {
            metadata.source = if session.game_id.parse::<u32>().is_ok() {
                "steam".to_string()
            } else if session.game_id.starts_with("playnite_") {
                "playnite".to_string()
            } else {
                "local".to_string()
            };
        }
        if metadata.hero_url.is_empty() { metadata.hero_url = session.hero_url.clone(); }
        if metadata.logo_url.is_empty() { metadata.logo_url = session.logo_url.clone(); }
        if metadata.cover_url.is_empty() { metadata.cover_url = session.cover_url.clone(); }
        if metadata.icon_url.is_empty() { metadata.icon_url = session.icon_url.clone(); }
        metadata.last_played = metadata.last_played.max(
            session.started_at.saturating_add((session.duration_mins as u64).saturating_mul(60))
        );

        let day = device.game_daily_minutes.entry(session.game_id.clone())
            .or_default().entry(session.date.clone()).or_insert(0);
        *day = day.saturating_add(session.duration_mins);

        if let Some((slot, weekday)) =
            parse_session_slot_weekday(&session.date, &session.start_time)
        {
            device.hourly_matrix[slot][weekday] =
                device.hourly_matrix[slot][weekday].saturating_add(session.duration_mins);
        }
        record_longest_session_by_month(&mut device.longest_session_by_month, &session);
        device.recent_sessions.push(session);
    }

    // Other computers' lifetime counters come exclusively from their cloud snapshots.
    for stat in &settings.synced_game_stats {
        if stat.device_id == current_device_id { continue; }
        let device = devices.entry(stat.device_id.clone())
            .or_insert_with(|| DevicePlaytimeAnalytics {
                device_id: stat.device_id.clone(),
                device_name: stat.device_name.clone(),
                ..Default::default()
            });
        if !stat.device_name.trim().is_empty() {
            device.device_name = stat.device_name.clone();
        }
        device.game_lifetime_minutes.insert(stat.game_id.clone(), stat.playtime_minutes);
        let metadata = device.game_metadata.entry(stat.game_id.clone()).or_default();
        if let Some(name) = name_lookup.get(&stat.game_id) {
            metadata.game_name = name.clone();
        } else if !stat.game_name.is_empty() {
            metadata.game_name = stat.game_name.clone();
        }
        if metadata.source.is_empty() { metadata.source = stat.source.clone(); }
        if metadata.hero_url.is_empty() { metadata.hero_url = stat.hero_url.clone(); }
        if metadata.logo_url.is_empty() { metadata.logo_url = stat.logo_url.clone(); }
        if metadata.cover_url.is_empty() { metadata.cover_url = stat.cover_url.clone(); }
        if metadata.icon_url.is_empty() { metadata.icon_url = stat.icon_url.clone(); }
        metadata.last_played = metadata.last_played.max(stat.last_played);
    }

    // Always include this machine, including before its first tracked session.
    let current_device = devices.entry(current_device_id.clone())
        .or_insert_with(|| DevicePlaytimeAnalytics {
            device_id: current_device_id.clone(),
            device_name: current_device_name.clone(),
            ..Default::default()
        });
    current_device.device_name = current_device_name.clone();

    // Lifetime counters are snapshots owned by one device. For the current device,
    // get_games reads this installation's Steam localconfig and local non-Steam history.
    for game in &games {
        current_device.game_lifetime_minutes.insert(
            game.id.clone(),
            game.playtime_minutes,
        );
        let metadata = current_device.game_metadata.entry(game.id.clone()).or_default();
        if is_placeholder_steam_app_name(&metadata.game_name) {
            metadata.game_name = name_lookup.get(&game.id).cloned().unwrap_or_else(|| game.name.clone());
        }
        // The game catalogue is the authoritative platform source; a watcher
        // session for a Playnite game would otherwise have labelled it "local".
        metadata.source = game.source.clone();
        if metadata.hero_url.is_empty() { metadata.hero_url = game.hero_url.clone(); }
        if metadata.logo_url.is_empty() { metadata.logo_url = game.logo_url.clone(); }
        if metadata.cover_url.is_empty() { metadata.cover_url = game.cover_url.clone(); }
        if metadata.icon_url.is_empty() { metadata.icon_url = game.icon_url.clone(); }
        metadata.last_played = metadata.last_played.max(game.last_played);
    }

    // Include Steam localconfig entries even when the games are no longer installed.
    if let (Some(path), Some(account)) = (steam_path.as_ref(), detect_active_steam_account()) {
        for (game_id, playtime) in read_local_playtime(path, account.account_id) {
            current_device.game_lifetime_minutes.insert(game_id.clone(), playtime.playtime_minutes);
            let metadata = current_device.game_metadata.entry(game_id.clone()).or_default();
            if is_placeholder_steam_app_name(&metadata.game_name) {
                metadata.game_name = name_lookup.get(&game_id).cloned()
                    .unwrap_or_else(|| format!("AppID {game_id}"));
            }
            if metadata.source.is_empty() { metadata.source = "steam".to_string(); }
            metadata.last_played = metadata.last_played.max(playtime.last_played);
            if game_id.parse::<u32>().is_ok() {
                let (hero, logo, cover, icon) = crate::steam_local::steam_cdn_urls(&game_id);
                if metadata.hero_url.is_empty() { metadata.hero_url = hero; }
                if metadata.logo_url.is_empty() { metadata.logo_url = logo; }
                if metadata.cover_url.is_empty() { metadata.cover_url = cover; }
                if metadata.icon_url.is_empty() { metadata.icon_url = icon; }
            }
        }
    }

    // Dated analytics intentionally use only finalized Game Launcher watcher sessions.
    // Steam localconfig contributes lifetime totals only, never historical daily activity.

    let mut device_analytics: Vec<DevicePlaytimeAnalytics> = devices.into_values().collect();
    for device in &mut device_analytics {
        // Device totals and heatmaps use dated sessions; lifetime counters use snapshots.
        device.daily_totals.clear();
        let mut session_minutes_by_game = HashMap::<String, u64>::new();
        let mut total_session_minutes = 0u64;
        for (game_id, days) in &device.game_daily_minutes {
            for (date, minutes) in days {
                let day = device.daily_totals.entry(date.clone()).or_insert(0);
                *day = day.saturating_add(*minutes);
                let game_total = session_minutes_by_game.entry(game_id.clone()).or_insert(0);
                *game_total = game_total.saturating_add(*minutes as u64);
                total_session_minutes = total_session_minutes.saturating_add(*minutes as u64);
            }
        }
        for (game_id, minutes) in session_minutes_by_game {
            // Steam lifetime totals must remain the localconfig/cloud snapshot value.
            // Session totals are a lifetime fallback only for non-Steam launchers.
            let is_shared_total = is_shared_lifetime_total(
                &game_id,
                device.game_metadata.get(&game_id).map(|metadata| metadata.source.as_str()),
            );
            if !is_shared_total {
                let lifetime = device.game_lifetime_minutes.entry(game_id).or_insert(0);
                *lifetime = (*lifetime).max(minutes);
            }
        }
        if device.total_sessions > 0 {
            device.avg_session_mins =
                (total_session_minutes / device.total_sessions as u64) as u32;
        }

        let ids: Vec<String> = device.game_lifetime_minutes.keys().cloned().collect();
        for game_id in ids {
            let metadata = device.game_metadata.entry(game_id.clone()).or_default();
            if metadata.game_name.is_empty() {
                metadata.game_name = name_lookup.get(&game_id).cloned()
                    .unwrap_or_else(|| format!("Jeu {game_id}"));
            }
            if game_id.parse::<u32>().is_ok() {
                let (hero, logo, cover, icon) = crate::steam_local::steam_cdn_urls(&game_id);
                if metadata.hero_url.is_empty() { metadata.hero_url = hero; }
                if metadata.logo_url.is_empty() { metadata.logo_url = logo; }
                if metadata.cover_url.is_empty() { metadata.cover_url = cover; }
                if metadata.icon_url.is_empty() { metadata.icon_url = icon; }
            }
        }

        device.recent_sessions.sort_by(|a, b| b.started_at.cmp(&a.started_at));
        device.recent_sessions.truncate(100);
    }
    device_analytics.sort_by(|a, b| a.device_name.to_lowercase().cmp(&b.device_name.to_lowercase()));

    // Global dated activity is the sum of each device's Game Launcher sessions.
    // Lifetime Steam counters are account-wide and are deduplicated per AppID below.
    let mut analytics = PlaytimeAnalytics {
        current_device_id,
        current_device_name,
        device_analytics,
        ..Default::default()
    };
    for device in &analytics.device_analytics {
        analytics.total_sessions = analytics.total_sessions.saturating_add(device.total_sessions);
        for (game_id, days) in &device.game_daily_minutes {
            let target = analytics.game_daily_minutes.entry(game_id.clone()).or_default();
            for (date, minutes) in days {
                let current = target.entry(date.clone()).or_insert(0);
                *current = (*current).saturating_add(*minutes);
            }
        }
        for (game_id, minutes) in &device.game_lifetime_minutes {
            let current = analytics.game_lifetime_minutes.entry(game_id.clone()).or_insert(0);
            let is_shared_total = is_shared_lifetime_total(
                game_id,
                device.game_metadata.get(game_id).map(|metadata| metadata.source.as_str()),
            );

            if is_shared_total {
                // Steam counters and imported Playnite library totals are already
                // synchronized between PCs. Keep one cumulative value per shared game ID.
                *current = (*current).max(*minutes);
            } else {
                // Device-owned local launchers add up; Steam and Playnite do not.
                *current = current.saturating_add(*minutes);
            }
        }
        for (date, count) in &device.daily_session_counts {
            let current = analytics.daily_session_counts.entry(date.clone()).or_insert(0);
            *current = current.saturating_add(*count);
        }
        for row in 0..4 {
            for col in 0..7 {
                analytics.hourly_matrix[row][col] =
                    analytics.hourly_matrix[row][col].saturating_add(device.hourly_matrix[row][col]);
            }
        }
        analytics.recent_sessions.extend(device.recent_sessions.iter().cloned());

        for (month, session) in &device.longest_session_by_month {
            let current = analytics.longest_session_by_month.entry(month.clone())
                .or_insert_with(|| session.clone());
            if session.duration_mins > current.duration_mins {
                *current = session.clone();
            }
        }
        for (game_id, metadata) in &device.game_metadata {
            let target = analytics.game_metadata.entry(game_id.clone())
                .or_insert_with(|| metadata.clone());
            if (target.game_name.is_empty() || target.game_name.starts_with("Jeu ")
                || target.game_name.starts_with("AppID ")) && !metadata.game_name.is_empty() {
                target.game_name = metadata.game_name.clone();
            }
            if target.source.is_empty() { target.source = metadata.source.clone(); }
            if target.hero_url.is_empty() { target.hero_url = metadata.hero_url.clone(); }
            if target.logo_url.is_empty() { target.logo_url = metadata.logo_url.clone(); }
            if target.cover_url.is_empty() { target.cover_url = metadata.cover_url.clone(); }
            if target.icon_url.is_empty() { target.icon_url = metadata.icon_url.clone(); }
            target.last_played = target.last_played.max(metadata.last_played);
        }
    }

    for days in analytics.game_daily_minutes.values() {
        for (date, minutes) in days {
            let day = analytics.daily_totals.entry(date.clone()).or_insert(0);
            *day = day.saturating_add(*minutes);
        }
    }

    let total_session_minutes: u64 = analytics.game_daily_minutes.values()
        .flat_map(|days| days.values()).map(|minutes| *minutes as u64).sum();
    if analytics.total_sessions > 0 {
        analytics.avg_session_mins =
            (total_session_minutes / analytics.total_sessions as u64) as u32;
    }

    analytics.recent_sessions.sort_by(|a, b| b.started_at.cmp(&a.started_at));
    analytics.recent_sessions.truncate(100);
    analytics
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct UpdateCheckResult {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_url: String,
    pub download_url: Option<String>,
    pub asset_name: Option<String>,
    pub notes: String,
}

#[derive(Debug, serde::Deserialize, Default)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Debug, serde::Deserialize, Default)]
struct GithubRelease {
    tag_name: String,
    html_url: String,
    body: Option<String>,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

fn parse_semver_tuple(raw: &str) -> (u64, u64, u64) {
    let clean = raw
        .trim()
        .trim_start_matches(['v', 'V'])
        .split(['-', '+'])
        .next()
        .unwrap_or("0.0.0");
    let mut parts = clean.split('.').map(|p| p.parse::<u64>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

fn pick_platform_asset(assets: &[GithubAsset]) -> Option<&GithubAsset> {
    #[cfg(target_os = "windows")]
    let exts = [".exe", ".msi"];
    #[cfg(target_os = "macos")]
    let exts = [".dmg", ".app.tar.gz"];
    #[cfg(target_os = "linux")]
    let exts = [".AppImage", ".deb"];
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    let exts: [&str; 0] = [];

    for ext in exts {
        if let Some(found) = assets
            .iter()
            .find(|a| a.name.to_ascii_lowercase().ends_with(&ext.to_ascii_lowercase()))
        {
            return Some(found);
        }
    }
    None
}

#[tauri::command]
pub fn get_app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[tauri::command]
pub async fn check_for_update() -> Result<UpdateCheckResult, String> {
    let current_version = env!("CARGO_PKG_VERSION").to_string();
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| format!("Client HTTP erreur: {e}"))?;

    let resp = client
        .get("https://api.github.com/repos/LeNomade75/game-launcher/releases/latest")
        .header("User-Agent", format!("Game-Launcher/{current_version}"))
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("Vérification mise à jour impossible: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("GitHub API HTTP {}", resp.status()));
    }

    let release: GithubRelease = resp
        .json()
        .await
        .map_err(|e| format!("Réponse release invalide: {e}"))?;

    let latest_version = release
        .tag_name
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();

    let update_available =
        parse_semver_tuple(&latest_version) > parse_semver_tuple(&current_version);
    let asset = pick_platform_asset(&release.assets);

    Ok(UpdateCheckResult {
        current_version,
        latest_version,
        update_available,
        release_url: release.html_url,
        download_url: asset.map(|a| a.browser_download_url.clone()),
        asset_name: asset.map(|a| a.name.clone()),
        notes: release.body.unwrap_or_default(),
    })
}

#[tauri::command]
pub async fn download_and_install_update(app: AppHandle, url: String, filename: String) -> Result<String, String> {
    let parsed_url = reqwest::Url::parse(&url)
        .map_err(|_| "URL de mise à jour invalide.".to_string())?;
    let allowed_initial_url = parsed_url.scheme() == "https"
        && parsed_url.host_str() == Some("github.com")
        && parsed_url.path().starts_with("/LeNomade75/game-launcher/releases/download/");
    if !allowed_initial_url {
        return Err("La mise à jour doit provenir des releases HTTPS officielles de Game Launcher.".to_string());
    }

    let safe_name: String = filename
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let safe_name = if safe_name.trim_matches('.').is_empty() {
        "Game-Launcher-Update.exe".to_string()
    } else {
        safe_name
    };

    let update_dir = std::env::temp_dir().join("game-launcher-updates");
    fs::create_dir_all(&update_dir).map_err(|e| format!("Dossier temp erreur: {e}"))?;
    let target_path = update_dir.join(&safe_name);

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(180))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            let next = attempt.url();
            let host_ok = matches!(
                next.host_str(),
                Some("github.com")
                    | Some("objects.githubusercontent.com")
                    | Some("release-assets.githubusercontent.com")
                    | Some("github-releases.githubusercontent.com")
            );
            if next.scheme() == "https" && host_ok && attempt.previous().len() < 5 {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()
        .map_err(|e| format!("Client HTTP erreur: {e}"))?;

    let resp = client
        .get(&url)
        .header("User-Agent", "Game-Launcher-Updater")
        .send()
        .await
        .map_err(|e| format!("Téléchargement échoué: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Téléchargement HTTP {}", resp.status()));
    }
    const MAX_UPDATE_BYTES: u64 = 1024 * 1024 * 1024;
    if resp.content_length().is_some_and(|len| len > MAX_UPDATE_BYTES) {
        return Err("Fichier de mise à jour trop volumineux.".to_string());
    }

    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("Lecture téléchargement échouée: {e}"))?;
    if bytes.is_empty() || bytes.len() as u64 > MAX_UPDATE_BYTES {
        return Err("Fichier de mise à jour vide ou trop volumineux.".to_string());
    }
    fs::write(&target_path, &bytes).map_err(|e| format!("Écriture fichier échouée: {e}"))?;

    // Start a tiny detached helper which waits for this process to exit before
    // opening the installer. The installer therefore never needs permission to
    // terminate Game Launcher or replace files while they are still in use.
    let launcher_pid = std::process::id();

    #[cfg(target_os = "windows")]
    {
        let helper_path = update_dir.join(format!("install-update-after-exit-{launcher_pid}.ps1"));
        let installer_path = target_path.to_string_lossy().replace('\'', "''");
        let script = format!(
            "$launcherPid = {launcher_pid}\n$installerPath = '{installer_path}'\nwhile (Get-Process -Id $launcherPid -ErrorAction SilentlyContinue) {{ Start-Sleep -Milliseconds 250 }}\nStart-Process -FilePath $installerPath\nRemove-Item -LiteralPath $PSCommandPath -Force -ErrorAction SilentlyContinue\n"
        );
        fs::write(&helper_path, script)
            .map_err(|e| format!("Écriture du programme de mise à jour impossible: {e}"))?;
        std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
            ])
            .arg(&helper_path)
            .spawn()
            .map_err(|e| format!("Démarrage du programme de mise à jour impossible: {e}"))?;
    }

    #[cfg(target_os = "macos")]
    {
        let helper_path = update_dir.join(format!("install-update-after-exit-{launcher_pid}.sh"));
        let installer_path = target_path.to_string_lossy().replace('\'', "'\\''");
        let script = format!(
            "#!/bin/sh\nlauncher_pid={launcher_pid}\ninstaller_path='{installer_path}'\nwhile kill -0 \"$launcher_pid\" 2>/dev/null; do sleep 0.25; done\nopen \"$installer_path\" >/dev/null 2>&1 || true\nrm -f -- \"$0\"\n"
        );
        fs::write(&helper_path, script)
            .map_err(|e| format!("Écriture du programme de mise à jour impossible: {e}"))?;
        std::process::Command::new("sh")
            .arg(&helper_path)
            .spawn()
            .map_err(|e| format!("Démarrage du programme de mise à jour impossible: {e}"))?;
    }

    #[cfg(target_os = "linux")]
    {
        let helper_path = update_dir.join(format!("install-update-after-exit-{launcher_pid}.sh"));
        let installer_path = target_path.to_string_lossy().replace('\'', "'\\''");
        let script = format!(
            "#!/bin/sh\nlauncher_pid={launcher_pid}\ninstaller_path='{installer_path}'\nwhile kill -0 \"$launcher_pid\" 2>/dev/null; do sleep 0.25; done\nxdg-open \"$installer_path\" >/dev/null 2>&1 || true\nrm -f -- \"$0\"\n"
        );
        fs::write(&helper_path, script)
            .map_err(|e| format!("Écriture du programme de mise à jour impossible: {e}"))?;
        std::process::Command::new("sh")
            .arg(&helper_path)
            .spawn()
            .map_err(|e| format!("Démarrage du programme de mise à jour impossible: {e}"))?;
    }

    let app_to_exit = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(450));
        app_to_exit.exit(0);
    });

    Ok(target_path.to_string_lossy().to_string())
}

#[cfg(test)]
mod prism_process_tests {
    use super::process_command_matches_prism_instance;
    use std::ffi::OsString;

    #[test]
    fn prism_instance_process_matches_game_dir_only_inside_instance() {
        let command = vec![
            OsString::from("java"),
            OsString::from("--gameDir"),
            OsString::from("/home/user/PrismLauncher/instances/Survival/minecraft"),
        ];
        assert!(process_command_matches_prism_instance(
            &command,
            "/home/user/PrismLauncher/instances/Survival"
        ));
        assert!(!process_command_matches_prism_instance(
            &command,
            "/home/user/PrismLauncher/instances/Creative"
        ));
    }
}
