use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use tauri::{AppHandle, Manager};

use crate::capture;
use crate::discord_rpc;
use crate::epic_local::{
    detect_epic_data_path, epic_known_process_names, find_epic_direct_launch,
    get_epic_game_details, is_ignored_epic_helper_process, launch_legendary_game, scan_epic_games,
};
use crate::launchers_local::{
    curated_external_artwork, get_external_game_details, is_external_launcher_source,
    is_ignored_launcher_helper, known_external_process_names, launch_external_launcher_game,
    scan_other_launcher_games,
};
use crate::models::{
    AppSettings, BoostSettings, BoostStatus, CacheCleanResult, CaptureItem, CaptureSettings,
    CustomGame, DiscordRpcStatus, Game, GameAchievementsSummary, GameDetails, PlaytimeAnalytics,
    PreferencesPayload, ProfileCustomization, ReplayStatus, ShareLinkResult, SteamSocialData,
};
use crate::optimizer;
use crate::overlay::{self, OverlayToastPayload};
use crate::plugins::{self, PluginInfo};
use crate::proc_scan::{is_launcher_frontend, ProcSnapshot};
use crate::steam_api::{
    fetch_auto_steam_social, fetch_game_achievements, fetch_game_details, fetch_hd_backdrop,
};
use crate::steam_local::{
    detect_active_steam_account, detect_running_steam_appid, detect_steam_path,
    read_local_playtime, read_steam_playtime_analytics, scan_steam_games,
};
use crate::storage::{load_settings, save_settings_to_disk};
use crate::watcher;

/// Installed libraries, reused by the running-game poll: it runs every few
/// seconds (UI + background watcher), even mid-game, and re-reading every
/// manifest, registry key and launcher database each time is the costliest
/// thing Kuro does while a game is running.
struct LibrarySnapshot {
    steam: Vec<Game>,
    epic: Vec<Game>,
    other: Vec<Game>,
    plugins: Vec<Game>,
    plugins_for: Vec<String>,
}

static LIBRARY_CACHE: Mutex<Option<(Instant, Arc<LibrarySnapshot>)>> = Mutex::new(None);
const LIBRARY_CACHE_TTL: Duration = Duration::from_secs(30);

/// `force` rescans now (library refresh); otherwise a snapshot under 30s old is reused.
fn library_snapshot(enabled_plugins: &[String], force: bool) -> Arc<LibrarySnapshot> {
    // Held while scanning so concurrent callers share one scan.
    let mut cache = LIBRARY_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if !force {
        if let Some((at, snap)) = cache.as_ref() {
            if at.elapsed() < LIBRARY_CACHE_TTL && snap.plugins_for == enabled_plugins {
                return Arc::clone(snap);
            }
        }
    }
    let snap = Arc::new(LibrarySnapshot {
        steam: scan_steam_games(),
        epic: scan_epic_games(),
        other: scan_other_launcher_games(),
        plugins: plugins::scan_plugin_games(enabled_plugins),
        plugins_for: enabled_plugins.to_vec(),
    });
    *cache = Some((Instant::now(), Arc::clone(&snap)));
    snap
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn today_ymd() -> String {
    let days = (now_unix() / 86_400) as i64;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02}")
}

fn normalize_win_path(p: &str) -> String {
    p.replace('/', "\\").trim().to_ascii_lowercase()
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
pub fn get_platform_info() -> crate::platform::PlatformInfo {
    crate::platform::platform_info()
}

#[tauri::command]
pub fn get_steam_path() -> Option<String> {
    detect_steam_path().map(|p| p.to_string_lossy().to_string())
}

#[tauri::command]
pub fn get_epic_path() -> Option<String> {
    detect_epic_data_path()
        .or_else(|| {
            #[cfg(target_os = "linux")]
            return crate::epic_local::native_linux_dir();
            #[cfg(not(target_os = "linux"))]
            None
        })
        .or_else(|| {
            // Linux: Heroic / Legendary config folder.
            crate::epic_local::legendary_sources()
                .into_iter()
                .next()
                .map(|s| s.config_dir)
        })
        .map(|p| p.to_string_lossy().to_string())
}

#[derive(serde::Serialize)]
pub struct LauncherDiagnostics {
    report: crate::diagnostics::DiagnosticsReport,
    /// Sanitized plain-text version, ready to share.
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
pub fn get_launcher_diagnostics() -> LauncherDiagnostics {
    collect_diagnostics()
}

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

#[tauri::command]
pub fn get_games(app: AppHandle) -> Vec<Game> {
    build_games(&app, true)
}

/// Same as `get_games` but may reuse a library scan up to 30s old (background use).
pub fn get_games_cached(app: &AppHandle) -> Vec<Game> {
    build_games(app, false)
}

fn build_games(app: &AppHandle, rescan: bool) -> Vec<Game> {
    let settings = load_settings(app);
    let library = library_snapshot(&settings.enabled_plugins, rescan);
    if rescan && settings.boost.directx_gpu_optimizations {
        // Before the first launch, so Windows starts each game on the dedicated GPU.
        let exes: Vec<String> = library
            .epic
            .iter()
            .chain(&library.other)
            .chain(&library.steam)
            .filter_map(|g| g.exe_path.clone())
            .collect();
        std::thread::spawn(move || optimizer::preassign_games_to_dgpu(&exes));
    }
    let fav_set: HashSet<String> = settings.favorites.into_iter().collect();

    let mut games = library.steam.clone();
    let mut seen_ids: HashSet<String> = games.iter().map(|g| g.id.clone()).collect();
    let mut title_index: HashMap<String, usize> = HashMap::new();
    for (idx, g) in games.iter().enumerate() {
        let key = normalize_game_title(&g.name);
        if !key.is_empty() {
            title_index.entry(key).or_insert(idx);
        }
    }

    for g in library.epic.iter().chain(&library.other).cloned() {
        if !seen_ids.insert(g.id.clone()) {
            continue;
        }
        let title_key = normalize_game_title(&g.name);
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
        games.push(g);
    }
    // Plugin games (e.g. Minecraft instances) are never merged by title: two
    // launchers can hold instances with the same name.
    for g in library.plugins.iter().cloned() {
        if seen_ids.insert(g.id.clone()) {
            games.push(g);
        }
    }
    let steam_path_opt = detect_steam_path();
    let playtime_map = match (&steam_path_opt, detect_active_steam_account()) {
        (Some(path), Some(acc)) => read_local_playtime(path, acc.account_id),
        _ => HashMap::new(),
    };

    let empty_lookup = HashMap::new();
    let log_analytics = steam_path_opt
        .as_ref()
        .map(|p| read_steam_playtime_analytics(p, &empty_lookup))
        .unwrap_or_default();

    let cutoff_14d_secs = now_unix().saturating_sub(14 * 86_400);
    let cutoff_14d_ymd = {
        let days = (cutoff_14d_secs / 86_400) as i64;
        let z = days + 719_468;
        let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
        let doe = (z - era * 146_097) as u64;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let y = (yoe as i64) + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let year = if m <= 2 { y + 1 } else { y };
        format!("{year:04}-{m:02}-{d:02}")
    };

    for custom in settings.custom_games {
        let size_on_disk = fs::metadata(&custom.exe_path).map(|m| m.len()).unwrap_or(0);
        let hero_url = custom.hero_url.unwrap_or_default();
        let cover_url = custom.cover_url.unwrap_or_default();
        games.push(Game {
            id: custom.id,
            appid: None,
            name: custom.name,
            source: "local".to_string(),
            size_on_disk,
            last_played: custom.last_played,
            playtime_minutes: 0,
            playtime_2weeks_minutes: 0,
            exe_path: Some(custom.exe_path),
            install_dir: None,
            hero_url: hero_url.clone(),
            logo_url: String::new(),
            cover_url: cover_url.clone(),
            icon_url: cover_url,
            is_favorite: false,
            tag: "Local".to_string(),
        });
    }

    for g in &mut games {
        g.is_favorite = fav_set.contains(&g.id);
        // Library lists only need small art; swap in cached thumbnails (generated in the background)
        g.cover_url = crate::thumbs::cached_or_queue(app, &g.cover_url, crate::thumbs::COVER_WIDTH);
        g.icon_url = crate::thumbs::cached_or_queue(app, &g.icon_url, crate::thumbs::ICON_WIDTH);

        if g.source == "steam" {
            if let Some(pt) = playtime_map.get(&g.id) {
                g.playtime_minutes = pt.playtime_minutes;
                g.playtime_2weeks_minutes = pt.playtime_2weeks_minutes;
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

        let tracked_total: u64 = settings
            .game_daily_playtime
            .get(&g.id)
            .map(|m| m.values().map(|&v| v as u64).sum())
            .unwrap_or(0);
        if tracked_total > g.playtime_minutes {
            g.playtime_minutes = tracked_total;
        }

        if g.playtime_2weeks_minutes == 0 {
            let log_14d: u64 = log_analytics
                .game_daily_minutes
                .get(&g.id)
                .map(|m| {
                    m.iter()
                        .filter(|(d, _)| d.as_str() >= cutoff_14d_ymd.as_str())
                        .map(|(_, &v)| v as u64)
                        .sum()
                })
                .unwrap_or(0);
            let live_14d: u64 = settings
                .game_daily_playtime
                .get(&g.id)
                .map(|m| {
                    m.iter()
                        .filter(|(d, _)| d.as_str() >= cutoff_14d_ymd.as_str())
                        .map(|(_, &v)| v as u64)
                        .sum()
                })
                .unwrap_or(0);
            g.playtime_2weeks_minutes = log_14d.max(live_14d);
        }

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
        } else if plugins::is_plugin_source(&g.source) {
            // Keep the plugin's own tag (e.g. "Prism · 1.20.1 · Fabric").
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

        // Linux: games installed through Heroic / Legendary.
        if let Some(result) = launch_legendary_game(&id, custom_args.as_deref()) {
            trigger_launch_boost_if_enabled(&settings, &id, gname, exe_path.clone());
            result?;
            settings.game_last_played.insert(id, now_unix());
            let entry = settings.activity_log.entry(today_ymd()).or_insert(0);
            *entry = entry.saturating_add(1);
            let _ = save_settings_to_disk(&app, &settings);
            return Ok(());
        }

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
            // Native launcher ids look like "namespace:item:app"; Heroic ids are bare.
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

    if plugins::is_plugin_source(&source) {
        let game = plugins::scan_plugin_games(&settings.enabled_plugins)
            .into_iter()
            .find(|g| g.id == id)
            .ok_or_else(|| "Instance introuvable (plugin désactivé ?)".to_string())?;
        trigger_launch_boost_if_enabled(&settings, &id, game.name.clone(), None);
        plugins::launch_plugin_game(&game)?;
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

    let path_str = exe_path.ok_or_else(|| "Chemin .exe manquant".to_string())?;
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
    #[cfg(not(target_os = "linux"))]
    let mut cmd = Command::new(path);
    if let Some(parent) = path.parent() {
        cmd.current_dir(parent);
    }
    if let Some(ref extra) = custom_args {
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

pub fn collect_running_games_and_pids(app: &AppHandle) -> (Vec<String>, Vec<u32>) {
    let settings = load_settings(app);
    let library = library_snapshot(&settings.enabled_plugins, false);
    let steam_games = &library.steam;
    let epic_games = &library.epic;
    let other_games = &library.other;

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
        ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet),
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

    let steam_ids: HashSet<&str> = steam_games.iter().map(|g| g.id.as_str()).collect();
    let mut proc_entries: Vec<(u32, PathBuf)> = Vec::new();
    for (pid, proc_info) in sys.processes() {
        let pid_u32 = pid.as_u32();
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

    // Games only identifiable by command line: Minecraft instances (Java) and,
    // on Linux, Epic games running under Wine/Proton via Heroic/Legendary.
    let plugin_games = &library.plugins;
    let cmdline_epic: Vec<&Game> = if cfg!(target_os = "linux") {
        epic_games.iter().filter(|g| g.install_dir.is_some()).collect()
    } else {
        Vec::new()
    };
    if !plugin_games.is_empty() || !cmdline_epic.is_empty() {
        let snapshot = ProcSnapshot::capture();
        for g in plugin_games {
            let pids = plugins::plugin_game_pids(g, &snapshot);
            if !pids.is_empty() {
                running_ids.insert(g.id.clone());
                matched_pids.extend(pids);
            }
        }
        for g in cmdline_epic {
            let pids = cmdline_game_pids(g, &snapshot);
            if !pids.is_empty() {
                running_ids.insert(g.id.clone());
                matched_pids.extend(pids);
            }
        }
    }

    (running_ids.into_iter().collect(), matched_pids.into_iter().collect())
}


/// Processes whose command line / cwd points inside the game's install folder,
/// excluding launcher front-ends (Heroic, Legendary, wineserver...).
fn cmdline_game_pids(game: &Game, snapshot: &ProcSnapshot) -> Vec<u32> {
    let Some(dir) = game.install_dir.as_deref() else {
        return Vec::new();
    };
    snapshot.pids_referencing_dir(Path::new(dir), |e| !is_launcher_frontend(e))
}

#[tauri::command]
pub fn get_gamepad_status() -> bool {
    crate::gamepad::is_connected()
}

#[tauri::command]
pub fn update_gamepad_settings(
    app: AppHandle,
    enabled: bool,
    home_shortcut: bool,
) -> Result<AppSettings, String> {
    let mut settings = load_settings(&app);
    settings.gamepad_enabled = enabled;
    settings.gamepad_home_shortcut = home_shortcut;
    save_settings_to_disk(&app, &settings)?;
    crate::gamepad::apply_settings(enabled, home_shortcut);
    Ok(settings)
}

#[tauri::command]
pub fn get_plugins(app: AppHandle) -> Vec<PluginInfo> {
    plugins::list_plugins(&load_settings(&app).enabled_plugins)
}

#[tauri::command]
pub fn set_plugin_enabled(
    app: AppHandle,
    id: String,
    enabled: bool,
) -> Result<Vec<PluginInfo>, String> {
    if !plugins::is_known_plugin(&id) {
        return Err(format!("Unknown plugin: {id}"));
    }
    let mut settings = load_settings(&app);
    settings.enabled_plugins.retain(|p| p != &id);
    if enabled {
        settings.enabled_plugins.push(id);
    }
    save_settings_to_disk(&app, &settings)?;
    Ok(plugins::list_plugins(&settings.enabled_plugins))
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

    if plugins::is_plugin_source(&source) {
        let settings = load_settings(&app);
        let game = plugins::scan_plugin_games(&settings.enabled_plugins)
            .into_iter()
            .find(|g| g.id == id)
            .ok_or_else(|| "Instance introuvable".to_string())?;
        target_pids = plugins::plugin_game_pids(&game, &ProcSnapshot::capture());
    } else if source == "steam" {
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
        let resolved_exe = exe_path.or_else(|| epic_game.exe_path.clone());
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
        if cfg!(target_os = "linux") {
            // Wine/Proton games only show their path in the command line.
            for pid in cmdline_game_pids(&epic_game, &ProcSnapshot::capture()) {
                if !target_pids.contains(&pid) {
                    target_pids.push(pid);
                }
            }
        }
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
        let exe_norm = if target_game.source == "riot"
            || target_game.source == "battlenet"
            || target_game.source == "roblox"
        {
            None
        } else {
            exe_path
                .or(target_game.exe_path)
                .map(|p| normalize_win_path(&p))
        };

        for (pid, proc_info) in sys.processes() {
            let proc_path = proc_info
                .exe()
                .map(|e| normalize_win_path(&e.to_string_lossy()))
                .unwrap_or_default();
            let proc_name = proc_info
                .exe()
                .and_then(|e| e.file_name())
                .map(|n| n.to_string_lossy().to_ascii_lowercase())
                .or_else(|| {
                    let n = proc_info.name().to_string_lossy().to_ascii_lowercase();
                    if n.is_empty() { None } else { Some(n) }
                });
            if proc_name
                .as_deref()
                .map(is_ignored_launcher_helper)
                .unwrap_or(false)
            {
                continue;
            }
            let by_dir = !proc_path.is_empty()
                && dir_prefix
                    .as_ref()
                    .map(|p| proc_path.starts_with(p))
                    .unwrap_or(false);
            let by_exe = !proc_path.is_empty()
                && exe_norm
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
                .into_iter()
                .find(|g| g.id == id)
                .map(|g| g.exe_path)
        });
        let path_str = resolved_exe.ok_or_else(|| "Chemin .exe introuvable".to_string())?;
        let norm_exe = normalize_win_path(&path_str);
        let fname = Path::new(&path_str)
            .file_name()
            .map(|n| n.to_string_lossy().to_ascii_lowercase());

        for (pid, proc_info) in sys.processes() {
            let Some(exe) = proc_info.exe() else {
                continue;
            };
            let proc_path = normalize_win_path(&exe.to_string_lossy());
            let proc_name = exe
                .file_name()
                .map(|n| n.to_string_lossy().to_ascii_lowercase());
            if proc_path == norm_exe || (fname.is_some() && fname == proc_name) {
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
    settings.reduced_motion = preferences.reduced_motion;
    settings.default_sort = preferences.default_sort;
    settings.hide_unplayed_quick = preferences.hide_unplayed_quick;
    settings.minimize_on_launch = preferences.minimize_on_launch;
    settings.process_poll_secs = preferences.process_poll_secs.clamp(2, 15);
    settings.auto_update = preferences.auto_update;
    settings.language = match preferences.language.trim().to_ascii_lowercase().as_str() {
        "en" | "es" | "de" | "fr" | "pl" => preferences.language.trim().to_ascii_lowercase(),
        _ => "fr".to_string(),
    };
    save_settings_to_disk(&app, &settings)?;
    Ok(settings)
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
                        if display_name.eq_ignore_ascii_case("Kuro")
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
                // Remove entire Kuro.app bundle if running from *.app/Contents/MacOS/*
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
) -> Result<CustomGame, String> {
    let clean_name = name.trim().to_string();
    let clean_exe = exe_path.trim().to_string();
    if clean_name.is_empty() || clean_exe.is_empty() {
        return Err("Le nom et le chemin .exe sont requis".to_string());
    }
    if !Path::new(&clean_exe).exists() {
        return Err("Le fichier .exe sélectionné n'existe pas".to_string());
    }

    let id = format!("local_{}", now_unix());
    let custom = CustomGame {
        id,
        name: clean_name,
        exe_path: clean_exe,
        hero_url: hero_url.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
        cover_url: cover_url.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
        last_played: 0,
    };

    let mut settings = load_settings(&app);
    settings.custom_games.push(custom.clone());
    save_settings_to_disk(&app, &settings)?;
    Ok(custom)
}

#[tauri::command]
pub fn remove_custom_game(app: AppHandle, game_id: String) -> Result<(), String> {
    let mut settings = load_settings(&app);
    settings.custom_games.retain(|g| g.id != game_id);
    settings.favorites.retain(|id| id != &game_id);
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

static GAME_DETAILS_CACHE: OnceLock<Mutex<HashMap<String, GameDetails>>> = OnceLock::new();

#[tauri::command]
pub async fn get_game_details(app: AppHandle, appid: String) -> Option<GameDetails> {
    let key = appid.trim().to_string();
    if key.is_empty() {
        return None;
    }
    let lang = load_settings(&app).language;
    // Details are language dependent (Steam store text, curated descriptions).
    let cache_key = format!("{lang}|{key}");

    let cache = GAME_DETAILS_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(cached) = guard.get(&cache_key) {
            return Some(cached.clone());
        }
    }

    let resolved = if let Some(ext) = get_external_game_details(&key, &lang) {
        Some(ext)
    } else if key.contains(':') || key.starts_with("epic_") {
        get_epic_game_details(&key)
    } else {
        fetch_game_details(&key, &lang).await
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

    let settings = load_settings(&app);
    let cache_key = format!("{}|{key}", settings.language);
    let cache = ACHIEVEMENTS_CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock() {
        if let Some(cached) = guard.get(&cache_key) {
            return Some(cached.clone());
        }
    }

    let resolved =
        fetch_game_achievements(&key, &settings.steam_api_key, &settings.language).await;
    if let Some(ref val) = resolved {
        if let Ok(mut guard) = cache.lock() {
            guard.insert(cache_key, val.clone());
        }
    }
    resolved
}

#[tauri::command]
pub fn update_discord_settings(
    app: AppHandle,
    _enabled: bool,
    _client_id: String,
    webhook_url: String,
) -> Result<AppSettings, String> {
    let clean_webhook = webhook_url.trim().to_string();
    if !clean_webhook.is_empty()
        && !(clean_webhook.starts_with("https://discord.com/api/webhooks/")
            || clean_webhook.starts_with("https://discordapp.com/api/webhooks/"))
    {
        return Err(
            "L'URL Webhook doit commencer par https://discord.com/api/webhooks/".to_string(),
        );
    }

    let mut settings = load_settings(&app);
    settings.discord_rpc_enabled = true;
    settings.discord_client_id = String::new();
    settings.discord_webhook_url = clean_webhook;
    save_settings_to_disk(&app, &settings)?;

    let active_game = detect_active_game_name(&app);
    discord_rpc::sync_discord_presence(
        true,
        discord_rpc::DEFAULT_DISCORD_CLIENT_ID,
        active_game.as_deref(),
    );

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
    let label = detect_active_game_name(&app).unwrap_or_else(|| "Kuro".to_string());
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
    } else if plugins::is_plugin_source(&source) {
        let settings = load_settings(&app);
        plugins::scan_plugin_games(&settings.enabled_plugins)
            .into_iter()
            .find(|g| g.id == id)
            .and_then(|g| g.install_dir)
            .ok_or_else(|| "Instance introuvable".to_string())?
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

    let mut next = prev;
    next.capture = capture_settings;
    save_settings_to_disk(&app, &next)?;
    capture::enforce_storage_limit(&app);

    if need_restart {
        capture::stop_replay_buffer_process();
        let _ = capture::start_replay_buffer(&app);
    }

    Ok(next)
}

pub fn detect_active_game_name(app: &AppHandle) -> Option<String> {
    let running = get_running_games(app.clone());
    if let Some(first_id) = running.first() {
        if let Some(name) = get_games_cached(app)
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

#[tauri::command]
pub fn get_playtime_analytics(app: AppHandle) -> PlaytimeAnalytics {
    let settings = load_settings(&app);
    let games = get_games_cached(&app);
    let mut name_lookup: HashMap<String, String> = HashMap::new();
    for g in &games {
        name_lookup.insert(g.id.clone(), g.name.clone());
    }

    let mut analytics = detect_steam_path()
        .map(|p| read_steam_playtime_analytics(&p, &name_lookup))
        .unwrap_or_default();

    // Sum hourly_matrix for exact Steam total session minutes before merging non-Steam sessions
    let mut total_session_mins: u64 = analytics
        .hourly_matrix
        .iter()
        .flat_map(|row| row.iter())
        .map(|&m| m as u64)
        .sum();

    // Merge tracked Epic & Local sessions into hourly matrix, counts, and recent timeline
    for mut sess in settings.tracked_sessions {
        if sess.duration_mins == 0 {
            continue;
        }
        if let Some(resolved_name) = name_lookup.get(&sess.game_id) {
            sess.game_name = resolved_name.clone();
        }
        if let Some((slot, weekday)) = parse_session_slot_weekday(&sess.date, &sess.start_time) {
            analytics.hourly_matrix[slot][weekday] =
                analytics.hourly_matrix[slot][weekday].saturating_add(sess.duration_mins);
        }
        let day_entry = analytics
            .game_daily_minutes
            .entry(sess.game_id.clone())
            .or_default()
            .entry(sess.date.clone())
            .or_insert(0);
        if sess.duration_mins > *day_entry {
            *day_entry = sess.duration_mins;
        }
        total_session_mins = total_session_mins.saturating_add(sess.duration_mins as u64);
        analytics.total_sessions += 1;
        analytics.recent_sessions.push(sess);
    }

    // Merge live tracked minutes (max per game+date so active/non-Steam sessions appear too)
    for (game_id, day_map) in settings.game_daily_playtime {
        let entry = analytics.game_daily_minutes.entry(game_id).or_default();
        for (date, mins) in day_map {
            let cur = entry.entry(date).or_insert(0);
            if mins > *cur {
                *cur = mins;
            }
        }
    }

    if analytics.total_sessions > 0 {
        analytics.avg_session_mins =
            (total_session_mins / analytics.total_sessions as u64) as u32;
    }

    analytics
        .recent_sessions
        .sort_by(|a, b| b.started_at.cmp(&a.started_at));
    analytics.recent_sessions.truncate(20);

    let mut recomputed_daily: HashMap<String, u32> = HashMap::new();
    for day_map in analytics.game_daily_minutes.values() {
        for (date, mins) in day_map {
            *recomputed_daily.entry(date.clone()).or_insert(0) += *mins;
        }
    }
    analytics.daily_totals = recomputed_daily;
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
    let exts: &[&str] = &[".exe", ".msi"];
    #[cfg(target_os = "macos")]
    let exts: &[&str] = &[".dmg"];
    // AppImage copies update through tauri-plugin-updater; this fallback only
    // hands a system package to the distro's installer.
    #[cfg(target_os = "linux")]
    let exts: &[&str] = if std::env::var_os("APPIMAGE").is_some() {
        &[]
    } else if Path::new("/usr/bin/dpkg").exists() {
        &[".deb"]
    } else {
        &[".rpm"]
    };
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    let exts: &[&str] = &[];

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
pub async fn check_for_update() -> Result<UpdateCheckResult, String> {
    let current_version = env!("CARGO_PKG_VERSION").to_string();
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| format!("Client HTTP erreur: {e}"))?;

    let resp = client
        .get("https://api.github.com/repos/blasteur1916/kuro-launcher/releases/latest")
        .header("User-Agent", format!("Kuro-Launcher/{current_version}"))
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
pub async fn download_and_install_update(url: String, filename: String) -> Result<String, String> {
    let allowed = url.starts_with("https://github.com/blasteur1916/kuro-launcher/")
        || url.starts_with("https://objects.githubusercontent.com/")
        || url.starts_with("https://release-assets.githubusercontent.com/");
    if !allowed {
        return Err("URL de mise à jour non autorisée.".to_string());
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
        "Kuro-Update.exe".to_string()
    } else {
        safe_name
    };

    let update_dir = std::env::temp_dir().join("kuro-updates");
    fs::create_dir_all(&update_dir).map_err(|e| format!("Dossier temp erreur: {e}"))?;
    let target_path = update_dir.join(&safe_name);

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(180))
        .build()
        .map_err(|e| format!("Client HTTP erreur: {e}"))?;

    let resp = client
        .get(&url)
        .header("User-Agent", "Kuro-Launcher-Updater")
        .send()
        .await
        .map_err(|e| format!("Téléchargement échoué: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Téléchargement HTTP {}", resp.status()));
    }

    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("Lecture téléchargement échouée: {e}"))?;
    fs::write(&target_path, &bytes).map_err(|e| format!("Écriture fichier échouée: {e}"))?;

    #[cfg(target_os = "windows")]
    crate::platform::open_uri(&target_path.to_string_lossy())
        .map_err(|e| format!("Lancement installeur échoué: {e}"))?;

    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(&target_path)
            .spawn()
            .map_err(|e| format!("Ouverture installeur échouée: {e}"))?;
    }

    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(&target_path)
            .spawn()
            .map_err(|e| format!("Ouverture installeur échouée: {e}"))?;
    }

    Ok(target_path.to_string_lossy().to_string())
}

/// Opens a Kuro GitHub page (release notes) in the default browser.
#[tauri::command]
pub fn open_release_page(url: String) -> Result<(), String> {
    if !url.starts_with("https://github.com/blasteur1916/kuro-launcher/") {
        return Err("URL non autorisée.".to_string());
    }
    crate::platform::open_uri(&url)
}

#[tauri::command]
pub async fn get_uninstalled_steam_games(app: AppHandle) -> Vec<Game> {
    let settings = load_settings(&app);
    let fav_set: HashSet<String> = settings.favorites.iter().cloned().collect();
    let installed_ids: HashSet<String> = scan_steam_games()
        .into_iter()
        .map(|g| g.id)
        .collect();

    // 1. Instant 100%-offline local scan from Steam's appcache/appinfo.vdf (includes 0h never-downloaded games)
    let mut owned = crate::steam_local::scan_uninstalled_steam_games_local(&installed_ids);

    // 2. Supplement from Steam Web API / public XML if API key is set or local appinfo was empty
    if owned.is_empty() || !settings.steam_api_key.trim().is_empty() {
        let mut seen: HashSet<String> = owned.iter().map(|g| g.id.clone()).collect();
        let remote = crate::steam_api::fetch_owned_steam_games(
            &settings.steam_api_key,
            &settings.steam_id,
            &installed_ids,
        )
        .await;
        for g in remote {
            if !installed_ids.contains(&g.id) && seen.insert(g.id.clone()) {
                owned.push(g);
            }
        }
    }

    for g in &mut owned {
        g.is_favorite = fav_set.contains(&g.id);
    }
    owned.sort_by(|a, b| {
        b.last_played
            .cmp(&a.last_played)
            .then_with(|| b.playtime_minutes.cmp(&a.playtime_minutes))
            .then_with(|| a.name.cmp(&b.name))
    });
    owned
}

#[tauri::command]
pub fn install_steam_game(appid: String) -> Result<(), String> {
    let clean = appid.trim();
    if clean.is_empty() || !clean.chars().all(|c| c.is_ascii_digit()) {
        return Err("AppID Steam invalide.".to_string());
    }
    let uri = format!("steam://install/{clean}");
    crate::platform::open_uri(&uri)
        .map_err(|e| format!("Impossible d'ouvrir l'installation Steam ({uri}): {e}"))
}
