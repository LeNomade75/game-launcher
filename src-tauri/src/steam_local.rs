use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use chrono::TimeZone;
#[cfg(target_os = "windows")]
use winreg::enums::HKEY_CURRENT_USER;
#[cfg(target_os = "windows")]
use winreg::RegKey;

use crate::models::{Game, PlaySession, PlaytimeAnalytics};
use crate::vdf::parse_vdf;

const EXCLUDED_APP_IDS: &[&str] = &[
    "228980",  // Steamworks Common Redistributables
    "1070560", // Steam Linux Runtime - Soldier
    "1391110", // Steam Linux Runtime - Sniper
    "1628350", // Steam Linux Runtime 3.0
    "1826330", // Proton EasyAntiCheat Runtime
    "1493710", // Proton Experimental
    "1887720", // Proton 7.0
    "2180100", // Proton 8.0
    "2348590", // Proton 9.0
    "2805730", // Proton Hotfix
    "961940",  // Proton 3.16
    "1054830", // Proton 4.2
    "1113280", // Proton 4.11
    "1245040", // Proton 5.0
    "1420170", // Proton 5.13
    "1580130", // Proton 6.3
    "250820",  // SteamVR
];

const EXCLUDED_NAME_PATTERNS: &[&str] = &[
    "proton",
    "steam linux runtime",
    "steamworks common redistributables",
    "dedicated server",
    "soundtrack",
    "sdk base",
];

#[cfg(target_os = "windows")]
pub fn detect_steam_path() -> Option<PathBuf> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu.open_subkey("Software\\Valve\\Steam").ok()?;
    let raw: String = key.get_value("SteamPath").ok()?;
    let normalized = raw.replace('/', "\\");
    let path = PathBuf::from(normalized);
    if path.exists() {
        Some(path)
    } else {
        None
    }
}

#[cfg(not(target_os = "windows"))]
pub fn detect_steam_path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    #[cfg(target_os = "macos")]
    let candidates = [home.join("Library/Application Support/Steam")];
    #[cfg(not(target_os = "macos"))]
    let candidates = [
        home.join(".local/share/Steam"),
        home.join(".steam/steam"),
        home.join(".steam/root"),
        home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
    ];
    candidates.into_iter().find(|p| p.exists())
}

pub fn get_library_folders(steam_path: &Path) -> Vec<PathBuf> {
    let mut folders = Vec::new();
    let mut seen = HashSet::new();

    let mut push_unique = |p: PathBuf| {
        // Resolve symlinks on Unix so ~/.steam/steam and ~/.local/share/Steam count once
        #[cfg(not(target_os = "windows"))]
        let key = fs::canonicalize(&p)
            .unwrap_or_else(|_| p.clone())
            .to_string_lossy()
            .to_string();
        #[cfg(target_os = "windows")]
        let key = p.to_string_lossy().to_ascii_lowercase();
        if seen.insert(key) && p.exists() {
            folders.push(p);
        }
    };

    push_unique(steam_path.to_path_buf());

    let vdf_path = steam_path.join("steamapps").join("libraryfolders.vdf");
    if let Ok(content) = fs::read_to_string(&vdf_path) {
        if let Ok(parsed) = parse_vdf(&content) {
            if let Some(libs) = parsed.get_ci("libraryfolders").and_then(|v| v.as_map()) {
                for entry in libs.values() {
                    if let Some(lib_path) = entry.get_str_ci("path") {
                        // vdf paths are already native on Unix; Windows ones may mix separators
                        #[cfg(target_os = "windows")]
                        let normalized = lib_path.replace('/', "\\");
                        #[cfg(not(target_os = "windows"))]
                        let normalized = lib_path.to_string();
                        push_unique(PathBuf::from(normalized));
                    }
                }
            }
        }
    }

    folders
}

fn is_excluded_tool(appid: &str, name: &str) -> bool {
    if EXCLUDED_APP_IDS.contains(&appid) {
        return true;
    }
    let lower = name.to_ascii_lowercase();
    EXCLUDED_NAME_PATTERNS.iter().any(|pat| lower.contains(pat))
}

pub fn steam_cdn_urls(appid: &str) -> (String, String, String, String) {
    // Legacy, unhashed CDN paths are fallbacks only. Newer Steam assets
    // require the hash returned by IStoreBrowseService (resolved during cloud sync).
    let base = format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{appid}");
    (
        format!("{base}/library_hero.jpg"),
        format!("{base}/library_logo.png"),
        format!("{base}/library_600x900.jpg"),
        format!("{base}/header.jpg"),
    )
}

#[derive(Default)]
struct ArtSlots {
    hero: Option<String>,
    logo: Option<String>,
    cover_2x: Option<String>,
    cover_1x: Option<String>,
    cover_cap: Option<String>,
    icon_hdr: Option<String>,
    icon_std: Option<String>,
}

fn classify_art_file(name_lower: &str, path: &Path, slots: &mut ArtSlots) {
    let p_str = || path.to_string_lossy().to_string();
    match name_lower {
        "library_hero.jpg" | "library_hero.png" => {
            if slots.hero.is_none() {
                slots.hero = Some(p_str());
            }
        }
        "library_hero_2x.jpg" | "library_hero_2x.png" => {
            slots.hero = Some(p_str());
        }
        "logo.png" | "library_logo.png" => {
            if slots.logo.is_none() {
                slots.logo = Some(p_str());
            }
        }
        "library_600x900_2x.jpg" | "library_600x900_2x.png" => {
            if slots.cover_2x.is_none() {
                slots.cover_2x = Some(p_str());
            }
        }
        "library_600x900.jpg" | "library_600x900.png" => {
            if slots.cover_1x.is_none() {
                slots.cover_1x = Some(p_str());
            }
        }
        "library_capsule.jpg" | "library_capsule.png" => {
            if slots.cover_cap.is_none() {
                slots.cover_cap = Some(p_str());
            }
        }
        "library_header.jpg" | "library_header.png" => {
            if slots.icon_hdr.is_none() {
                slots.icon_hdr = Some(p_str());
            }
        }
        "header.jpg" | "header.png" => {
            if slots.icon_std.is_none() {
                slots.icon_std = Some(p_str());
            }
        }
        _ => {}
    }
}

fn scan_art_dir(dir: &Path, depth: u8, slots: &mut ArtSlots) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if depth < 2 {
                scan_art_dir(&path, depth + 1, slots);
            }
            continue;
        }
        let Some(fname) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let lower = fname.to_ascii_lowercase();
        if lower.contains("blur") {
            continue;
        }
        classify_art_file(&lower, &path, slots);
    }
}

pub fn find_local_steam_art(
    steam_path: &Path,
    appid: &str,
) -> (Option<String>, Option<String>, Option<String>, Option<String>) {
    let cache_root = steam_path.join("appcache").join("librarycache");
    let mut slots = ArtSlots::default();

    let app_dir = cache_root.join(appid);
    if app_dir.is_dir() {
        scan_art_dir(&app_dir, 0, &mut slots);
    }

    // Legacy flat cache filenames: <appid>_<kind>.jpg|png
    let flat_checks: &[(&str, &str)] = &[
        ("library_hero.jpg", "library_hero.jpg"),
        ("library_hero.png", "library_hero.png"),
        ("logo.png", "logo.png"),
        ("library_600x900_2x.jpg", "library_600x900_2x.jpg"),
        ("library_600x900.jpg", "library_600x900.jpg"),
        ("library_capsule.jpg", "library_capsule.jpg"),
        ("library_header.jpg", "library_header.jpg"),
        ("header.jpg", "header.jpg"),
    ];
    for (suffix, normalized_name) in flat_checks {
        let candidate = cache_root.join(format!("{appid}_{suffix}"));
        if candidate.is_file() {
            classify_art_file(normalized_name, &candidate, &mut slots);
        }
    }

    let cover = slots.cover_2x.or(slots.cover_1x).or(slots.cover_cap);
    let icon = slots.icon_hdr.or(slots.icon_std);
    (slots.hero, slots.logo, cover, icon)
}

pub fn scan_steam_games() -> Vec<Game> {
    let Some(steam_path) = detect_steam_path() else {
        return Vec::new();
    };

    let libraries = get_library_folders(&steam_path);
    let mut games = Vec::new();
    let mut seen_appids = HashSet::new();

    for lib in libraries {
        let steamapps = lib.join("steamapps");
        let Ok(entries) = fs::read_dir(&steamapps) else {
            continue;
        };

        for entry in entries.flatten() {
            let file_name = entry.file_name();
            let file_name_str = file_name.to_string_lossy();
            if !file_name_str.starts_with("appmanifest_") || !file_name_str.ends_with(".acf") {
                continue;
            }

            let Ok(content) = fs::read_to_string(entry.path()) else {
                continue;
            };
            let Ok(parsed) = parse_vdf(&content) else {
                continue;
            };
            let Some(app_state) = parsed.get_ci("AppState") else {
                continue;
            };

            let Some(appid) = app_state.get_str_ci("appid").map(|s| s.trim().to_string()) else {
                continue;
            };
            let Some(name) = app_state.get_str_ci("name").map(|s| s.trim().to_string()) else {
                continue;
            };

            if appid.is_empty() || name.is_empty() || is_excluded_tool(&appid, &name) {
                continue;
            }
            if !seen_appids.insert(appid.clone()) {
                continue;
            }

            let size_on_disk = app_state
                .get_str_ci("SizeOnDisk")
                .and_then(|s| s.trim().parse::<u64>().ok())
                .unwrap_or(0);
            let last_played = app_state
                .get_str_ci("LastPlayed")
                .and_then(|s| s.trim().parse::<u64>().ok())
                .unwrap_or(0);
            let install_dir = app_state
                .get_str_ci("installdir")
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .map(|dir| {
                    lib.join("steamapps")
                        .join("common")
                        .join(dir)
                        .to_string_lossy()
                        .to_string()
                });

            let (cdn_hero, cdn_logo, cdn_cover, cdn_icon) = steam_cdn_urls(&appid);
            let (local_hero, local_logo, local_cover, local_icon) =
                find_local_steam_art(&steam_path, &appid);
            let hero_url = local_hero.unwrap_or(cdn_hero);
            let logo_url = local_logo.unwrap_or(cdn_logo);
            let cover_url = local_cover.unwrap_or(cdn_cover);
            let icon_url = local_icon.unwrap_or(cdn_icon);

            games.push(Game {
                id: appid.clone(),
                appid: Some(appid),
                name,
                source: "steam".to_string(),
                size_on_disk,
                last_played,
                playtime_minutes: 0,
                playtime_2weeks_minutes: 0,
                exe_path: None,
                install_dir,
                hero_url,
                logo_url,
                cover_url,
                icon_url,
                is_favorite: false,
                tag: String::new(),
            });
        }
    }

    games
}

#[cfg(target_os = "windows")]
pub fn detect_running_steam_appid() -> Option<String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu.open_subkey("Software\\Valve\\Steam").ok()?;
    let running_id: u32 = key.get_value("RunningAppID").ok()?;
    if running_id > 0 {
        Some(running_id.to_string())
    } else {
        None
    }
}

#[cfg(not(target_os = "windows"))]
pub fn detect_running_steam_appid() -> Option<String> {
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    let registry = [
        home.join(".steam/registry.reg"),
        home.join(".var/app/com.valvesoftware.Steam/.steam/registry.reg"),
    ]
    .into_iter()
    .find_map(|p| fs::read_to_string(p).ok())?;
    registry.lines().find_map(|line| {
        let rest = line.trim().strip_prefix("\"RunningAppID\"=dword:")?;
        let id = u32::from_str_radix(rest.trim(), 16).ok()?;
        (id > 0).then(|| id.to_string())
    })
}

const STEAM_ID64_BASE: u64 = 76561197960265728;

#[derive(Debug, Clone)]
pub struct LocalSteamAccount {
    pub steam_id: String,
    pub account_id: u64,
    pub persona_name: String,
}

#[derive(Debug, Clone)]
pub struct LocalSteamFriend {
    pub steam_id: String,
    pub persona_name: String,
    pub avatar_hash: String,
}

pub fn parse_loginusers_content(content: &str) -> Option<LocalSteamAccount> {
    let parsed = parse_vdf(content).ok()?;
    let users = parsed.get_ci("users")?.as_map()?;

    let mut best: Option<(bool, u64, LocalSteamAccount)> = None;

    for (steam_id_str, val) in users {
        let Ok(steam_id64) = steam_id_str.trim().parse::<u64>() else {
            continue;
        };
        if steam_id64 <= STEAM_ID64_BASE {
            continue;
        }
        let account_id = steam_id64 - STEAM_ID64_BASE;
        let persona_name = val
            .get_str_ci("PersonaName")
            .or_else(|| val.get_str_ci("AccountName"))
            .unwrap_or("Joueur Steam")
            .trim()
            .to_string();
        let most_recent = val
            .get_str_ci("MostRecent")
            .map(|s| s.trim() == "1")
            .unwrap_or(false);
        let timestamp = val
            .get_str_ci("Timestamp")
            .and_then(|s| s.trim().parse::<u64>().ok())
            .unwrap_or(0);

        let candidate = LocalSteamAccount {
            steam_id: steam_id_str.trim().to_string(),
            account_id,
            persona_name,
        };

        let replace = match &best {
            None => true,
            Some((prev_recent, prev_ts, _)) => {
                (most_recent && !*prev_recent)
                    || (most_recent == *prev_recent && timestamp > *prev_ts)
            }
        };

        if replace {
            best = Some((most_recent, timestamp, candidate));
        }
    }

    best.map(|(_, _, acc)| acc)
}

pub fn detect_active_steam_account() -> Option<LocalSteamAccount> {
    let steam_path = detect_steam_path()?;
    let loginusers_path = steam_path.join("config").join("loginusers.vdf");
    let content = fs::read_to_string(loginusers_path).ok()?;
    parse_loginusers_content(&content)
}

pub fn parse_localconfig_friends(content: &str, self_account_id: u64) -> Vec<LocalSteamFriend> {
    let Ok(parsed) = parse_vdf(content) else {
        return Vec::new();
    };
    let Some(friends_map) = parsed
        .get_ci("UserLocalConfigStore")
        .and_then(|v| v.get_ci("friends"))
        .and_then(|v| v.as_map())
    else {
        return Vec::new();
    };

    let mut out = Vec::new();
    for (key, val) in friends_map {
        let Ok(id32) = key.trim().parse::<u64>() else {
            continue;
        };
        if id32 == 0 || id32 == self_account_id {
            continue;
        }
        let Some(persona_name) = val
            .get_str_ci("name")
            .or_else(|| val.get_str_ci("NameHistory"))
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let avatar_hash = val
            .get_str_ci("avatar")
            .map(|s| s.trim().to_string())
            .unwrap_or_default();

        out.push(LocalSteamFriend {
            steam_id: (STEAM_ID64_BASE + id32).to_string(),
            persona_name,
            avatar_hash,
        });
    }
    out
}

pub fn read_local_friends(steam_path: &Path, account_id: u64) -> Vec<LocalSteamFriend> {
    let path = steam_path
        .join("userdata")
        .join(account_id.to_string())
        .join("config")
        .join("localconfig.vdf");
    let Ok(content) = fs::read_to_string(path) else {
        return Vec::new();
    };
    parse_localconfig_friends(&content, account_id)
}

pub fn local_avatar_path(steam_path: &Path, steam_id: &str) -> Option<String> {
    let candidate = steam_path
        .join("config")
        .join("avatarcache")
        .join(format!("{steam_id}.png"));
    if candidate.exists() {
        Some(candidate.to_string_lossy().to_string())
    } else {
        None
    }
}

#[derive(Debug, Clone, Default)]
pub struct LocalPlaytime {
    pub playtime_minutes: u64,
    pub playtime_2weeks_minutes: u64,
    pub last_played: u64,
}

pub fn parse_localconfig_playtime(content: &str) -> HashMap<String, LocalPlaytime> {
    let mut out = HashMap::new();
    let Ok(parsed) = parse_vdf(content) else {
        return out;
    };
    let Some(apps) = parsed
        .get_ci("UserLocalConfigStore")
        .and_then(|v| v.get_ci("Software"))
        .and_then(|v| v.get_ci("Valve"))
        .and_then(|v| v.get_ci("Steam"))
        .and_then(|v| v.get_ci("apps"))
        .and_then(|v| v.as_map())
    else {
        return out;
    };

    for (appid, val) in apps {
        let playtime_minutes = val
            .get_str_ci("Playtime")
            .and_then(|s| s.trim().parse::<u64>().ok())
            .unwrap_or(0);
        let playtime_2weeks_minutes = val
            .get_str_ci("Playtime2Weeks")
            .and_then(|s| s.trim().parse::<u64>().ok())
            .unwrap_or(0);
        let last_played = val
            .get_str_ci("LastPlayed")
            .and_then(|s| s.trim().parse::<u64>().ok())
            .unwrap_or(0);

        if playtime_minutes > 0 || playtime_2weeks_minutes > 0 || last_played > 0 {
            out.insert(
                appid.trim().to_string(),
                LocalPlaytime {
                    playtime_minutes,
                    playtime_2weeks_minutes,
                    last_played,
                },
            );
        }
    }

    out
}

pub fn read_local_playtime(steam_path: &Path, account_id: u64) -> HashMap<String, LocalPlaytime> {
    let path = steam_path
        .join("userdata")
        .join(account_id.to_string())
        .join("config")
        .join("localconfig.vdf");
    let Ok(content) = fs::read_to_string(path) else {
        return HashMap::new();
    };
    parse_localconfig_playtime(&content)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn parse_log_timestamp(line: &str) -> Option<(String, String, u32, usize, u64)> {
    // Format: [2026-12-05 21:53:07] ...
    if !line.starts_with('[') || line.len() < 21 {
        return None;
    }
    let ts = &line[1..20];
    if ts.as_bytes().get(4) != Some(&b'-')
        || ts.as_bytes().get(7) != Some(&b'-')
        || ts.as_bytes().get(10) != Some(&b' ')
        || ts.as_bytes().get(13) != Some(&b':')
        || ts.as_bytes().get(16) != Some(&b':')
    {
        return None;
    }
    let y: i64 = ts[0..4].parse().ok()?;
    let m: i64 = ts[5..7].parse().ok()?;
    let d: i64 = ts[8..10].parse().ok()?;
    let hh: u32 = ts[11..13].parse().ok()?;
    let mm: u32 = ts[14..16].parse().ok()?;
    let ss: u32 = ts[17..19].parse().ok()?;

    let days = days_from_civil(y, m, d);
    if days < 0 {
        return None;
    }
    // 1970-01-01 was Thursday (index 3 in Mon=0..Sun=6)
    let weekday_mon0 = ((days + 3).rem_euclid(7)) as usize;

    // Steam log timestamps are written in the machine's local timezone. Convert
    // them as local wall-clock values so they match watcher timestamps and cloud sessions.
    let local_date = chrono::NaiveDate::from_ymd_opt(y as i32, m as u32, d as u32)?;
    let local_time = local_date.and_hms_opt(hh, mm, ss)?;
    let unix_secs = match chrono::Local.from_local_datetime(&local_time) {
        chrono::LocalResult::Single(value) => value.timestamp(),
        chrono::LocalResult::Ambiguous(first, second) => {
            first.timestamp().min(second.timestamp())
        }
        chrono::LocalResult::None => return None,
    };
    if unix_secs < 0 {
        return None;
    }
    let unix_secs = unix_secs as u64;

    Some((
        ts[0..10].to_string(),
        ts[11..16].to_string(),
        hh,
        weekday_mon0,
        unix_secs,
    ))
}

fn steam_app_fallback_name(appid: &str) -> Option<&'static str> {
    // Names for games that may appear in Steam's logs even when they are not
    // currently installed and therefore absent from scan_steam_games().
    match appid {
        "1091500" => Some("Cyberpunk 2077"),
        _ => None,
    }
}

pub fn parse_gameprocess_log(
    content: &str,
    name_lookup: &HashMap<String, String>,
) -> PlaytimeAnalytics {
    let mut analytics = PlaytimeAnalytics::default();
    let mut active_starts: HashMap<String, (String, String, u32, usize, u64)> = HashMap::new();
    let mut total_session_mins: u64 = 0;
    // Steam may copy overlapping events into both gameprocess_log files during rotation.
    // Ignore identical log records so the same start/stop pair cannot be counted twice.
    let mut seen_log_lines: HashSet<String> = HashSet::new();

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || !seen_log_lines.insert(line.to_string()) {
            continue;
        }
        let Some((date, hh_mm, hour, weekday, unix_ts)) = parse_log_timestamp(line) else {
            continue;
        };
        let rest = &line[21..].trim_start();

        if let Some(after_appid) = rest.strip_prefix("AppID ") {
            if let Some((appid_str, tail)) = after_appid.split_once(' ') {
                if tail.starts_with("adding PID ") {
                    active_starts
                        .entry(appid_str.trim().to_string())
                        .or_insert((date, hh_mm, hour, weekday, unix_ts));
                }
            }
        } else if let Some(after_rem) = rest.strip_prefix("Remove ") {
            if let Some(appid_str) = after_rem.strip_suffix(" from running list") {
                let appid = appid_str.trim().to_string();
                if let Some((s_date, s_time, s_hour, s_weekday, s_unix)) =
                    active_starts.remove(&appid)
                {
                    if unix_ts >= s_unix {
                        let diff_secs = unix_ts - s_unix;
                        // Ignore abnormally long orphaned markers (> 14h)
                        if diff_secs <= 14 * 3600 {
                            let mins = ((diff_secs / 60).max(1)) as u32;
                            *analytics
                                .game_daily_minutes
                                .entry(appid.clone())
                                .or_default()
                                .entry(s_date.clone())
                                .or_insert(0) += mins;

                            *analytics.daily_totals.entry(s_date.clone()).or_insert(0) += mins;

                            let slot = match s_hour {
                                0..=7 => 0,
                                8..=11 => 1,
                                12..=17 => 2,
                                _ => 3,
                            };
                            analytics.hourly_matrix[slot][s_weekday] += mins;

                            total_session_mins += mins as u64;
                            analytics.total_sessions += 1;

                            let game_name = name_lookup
                                .get(&appid)
                                .cloned()
                                .or_else(|| steam_app_fallback_name(&appid).map(str::to_string))
                                .unwrap_or_else(|| format!("AppID {appid}"));

                            // Steam CDN artwork is keyed by AppID, so it can also
                            // provide fallback covers for games no longer installed locally.
                            let (hero_url, logo_url, cover_url, icon_url) = steam_cdn_urls(&appid);
                            analytics.recent_sessions.push(PlaySession {
                                // Steam log imports predate device-aware tracking. Keep their
                                // device identity empty rather than inventing a session ID.
                                session_id: String::new(),
                                device_id: String::new(),
                                device_name: String::new(),
                                game_id: appid,
                                game_name,
                                hero_url,
                                logo_url,
                                cover_url,
                                icon_url,
                                date: s_date,
                                start_time: s_time,
                                duration_mins: mins,
                                started_at: s_unix,
                            });
                        }
                    }
                }
            }
        }
    }

    if analytics.total_sessions > 0 {
        analytics.avg_session_mins = (total_session_mins / analytics.total_sessions as u64) as u32;
    }
    // Keep every session from Steam's retained process logs so the caller can
    // reconcile them against watcher sessions before applying display limits.
    analytics
        .recent_sessions
        .sort_by(|a, b| b.started_at.cmp(&a.started_at));

    analytics
}

pub fn read_steam_log_appids(steam_path: &Path) -> Vec<String> {
    let logs_dir = steam_path.join("logs");
    let mut ids = HashSet::new();
    for file in ["gameprocess_log.previous.txt", "gameprocess_log.txt"] {
        let Ok(content) = fs::read_to_string(logs_dir.join(file)) else {
            continue;
        };
        for line in content.lines() {
            let Some((_, rest)) = line.trim().split_once("] ") else {
                continue;
            };
            let appid = rest
                .strip_prefix("AppID ")
                .and_then(|s| s.split_whitespace().next())
                .or_else(|| rest.strip_prefix("Remove ").and_then(|s| s.split_whitespace().next()));
            if let Some(id) = appid.filter(|id| id.parse::<u32>().is_ok()) {
                ids.insert(id.to_string());
            }
        }
    }
    let mut result: Vec<String> = ids.into_iter().collect();
    result.sort();
    result
}

pub fn read_steam_playtime_analytics(
    steam_path: &Path,
    name_lookup: &HashMap<String, String>,
) -> PlaytimeAnalytics {
    let logs_dir = steam_path.join("logs");
    let mut combined = String::new();
    if let Ok(prev) = fs::read_to_string(logs_dir.join("gameprocess_log.previous.txt")) {
        combined.push_str(&prev);
        combined.push('\n');
    }
    if let Ok(curr) = fs::read_to_string(logs_dir.join("gameprocess_log.txt")) {
        combined.push_str(&curr);
    }
    if combined.is_empty() {
        return PlaytimeAnalytics::default();
    }
    parse_gameprocess_log(&combined, name_lookup)
}

fn read_u32_le(data: &[u8], pos: &mut usize) -> Option<u32> {
    let slice = data.get(*pos..*pos + 4)?;
    *pos += 4;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn read_i64_le(data: &[u8], pos: &mut usize) -> Option<i64> {
    let slice = data.get(*pos..*pos + 8)?;
    *pos += 8;
    Some(i64::from_le_bytes([
        slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
    ]))
}

fn read_cstr(data: &[u8], pos: &mut usize) -> Option<String> {
    let start = *pos;
    let rel_end = data.get(start..)?.iter().position(|&b| b == 0)?;
    let s = String::from_utf8_lossy(&data[start..start + rel_end]).to_string();
    *pos = start + rel_end + 1;
    Some(s)
}

fn read_vdf_key<'a>(
    data: &'a [u8],
    pos: &mut usize,
    string_table: Option<&'a [String]>,
) -> Option<std::borrow::Cow<'a, str>> {
    if let Some(table) = string_table {
        let idx = read_u32_le(data, pos)? as usize;
        table.get(idx).map(|s| std::borrow::Cow::Borrowed(s.as_str()))
    } else {
        read_cstr(data, pos).map(std::borrow::Cow::Owned)
    }
}

fn walk_appinfo_map(
    data: &[u8],
    end: usize,
    pos: &mut usize,
    string_table: Option<&[String]>,
    in_common: bool,
    depth: u8,
    out_name: &mut Option<String>,
    out_type: &mut Option<String>,
) {
    if depth > 12 {
        return;
    }
    while *pos < end {
        let tag = data[*pos];
        *pos += 1;
        if tag == 0x08 {
            return;
        }
        let Some(key) = read_vdf_key(data, pos, string_table) else {
            return;
        };
        match tag {
            0x00 => {
                let is_common = in_common || (depth == 1 && key.eq_ignore_ascii_case("common"));
                walk_appinfo_map(
                    data,
                    end,
                    pos,
                    string_table,
                    is_common,
                    depth + 1,
                    out_name,
                    out_type,
                );
            }
            0x01 => {
                let Some(val) = read_cstr(data, pos) else {
                    return;
                };
                if in_common {
                    if key.eq_ignore_ascii_case("name") && out_name.is_none() {
                        *out_name = Some(val);
                    } else if key.eq_ignore_ascii_case("type") && out_type.is_none() {
                        *out_type = Some(val);
                    }
                }
            }
            0x02 | 0x03 | 0x04 | 0x06 => {
                if *pos + 4 > end {
                    return;
                }
                *pos += 4;
            }
            0x05 => {
                // UTF-16LE null-terminated wide string
                while *pos + 1 < end {
                    let lo = data[*pos];
                    let hi = data[*pos + 1];
                    *pos += 2;
                    if lo == 0 && hi == 0 {
                        break;
                    }
                }
            }
            0x07 | 0x0A => {
                if *pos + 8 > end {
                    return;
                }
                *pos += 8;
            }
            _ => return,
        }
    }
}

/// Parses Steam's binary `appcache/appinfo.vdf` (v27/v28/v29) and returns
/// `(appid, name)` for every entry whose `common.type` is `"Game"`.
pub fn parse_appinfo_vdf_games(data: &[u8]) -> Vec<(String, String)> {
    let mut pos = 0usize;
    let Some(magic) = read_u32_le(data, &mut pos) else {
        return Vec::new();
    };
    let is_v29 = magic == 0x0756_4429;
    let has_bin_hash = magic == 0x0756_4428 || is_v29;
    if magic != 0x0756_4427 && !has_bin_hash {
        return Vec::new();
    }
    let Some(_universe) = read_u32_le(data, &mut pos) else {
        return Vec::new();
    };

    let string_table: Option<Vec<String>> = if is_v29 {
        let Some(offset) = read_i64_le(data, &mut pos) else {
            return Vec::new();
        };
        if offset <= 0 || (offset as usize) >= data.len() {
            return Vec::new();
        }
        let mut spos = offset as usize;
        let Some(count) = read_u32_le(data, &mut spos) else {
            return Vec::new();
        };
        let mut table = Vec::with_capacity((count as usize).min(200_000));
        for _ in 0..count {
            let Some(s) = read_cstr(data, &mut spos) else {
                break;
            };
            table.push(s);
        }
        Some(table)
    } else {
        None
    };

    let mut out = Vec::new();
    let header_rest_size = if has_bin_hash { 60usize } else { 40usize };

    while pos + 8 <= data.len() {
        let Some(appid) = read_u32_le(data, &mut pos) else {
            break;
        };
        if appid == 0 {
            break;
        }
        let Some(size) = read_u32_le(data, &mut pos) else {
            break;
        };
        let entry_end = pos.saturating_add(size as usize).min(data.len());
        if pos + header_rest_size >= entry_end {
            pos = entry_end;
            continue;
        }
        pos += header_rest_size;

        let mut name: Option<String> = None;
        let mut app_type: Option<String> = None;
        walk_appinfo_map(
            data,
            entry_end,
            &mut pos,
            string_table.as_deref(),
            false,
            0,
            &mut name,
            &mut app_type,
        );

        if let (Some(n), Some(t)) = (name, app_type) {
            let clean_name = n.trim();
            if t.eq_ignore_ascii_case("game") && !clean_name.is_empty() {
                out.push((appid.to_string(), clean_name.to_string()));
            }
        }
        pos = entry_end;
    }

    out
}

/// Instant 100%-offline scan of all owned, uninstalled Steam games (including 0h never-downloaded)
/// directly from `appcache/appinfo.vdf` + `userdata/*/config/localconfig.vdf`.
pub fn scan_uninstalled_steam_games_local(installed_ids: &HashSet<String>) -> Vec<Game> {
    let Some(steam_path) = detect_steam_path() else {
        return Vec::new();
    };
    let Ok(bytes) = fs::read(steam_path.join("appcache").join("appinfo.vdf")) else {
        return Vec::new();
    };
    let all_games = parse_appinfo_vdf_games(&bytes);
    if all_games.is_empty() {
        return Vec::new();
    }

    let active_acc = detect_active_steam_account();
    let mut playtime_map = active_acc
        .as_ref()
        .map(|acc| read_local_playtime(&steam_path, acc.account_id))
        .unwrap_or_default();
    if playtime_map.is_empty() {
        if let Ok(entries) = fs::read_dir(steam_path.join("userdata")) {
            for entry in entries.flatten() {
                if let Ok(acc_id) = entry.file_name().to_string_lossy().parse::<u64>() {
                    for (k, v) in read_local_playtime(&steam_path, acc_id) {
                        playtime_map.entry(k).or_insert(v);
                    }
                }
            }
        }
    }

    // appinfo.vdf is a catalog cache, not proof of ownership. Restrict results
    // to AppIDs present in a local account's playtime data or Steam's library artwork
    // cache, which also covers owned games that have never been downloaded.
    let mut owned_ids: HashSet<String> = playtime_map.keys().cloned().collect();
    let librarycache_dir = steam_path.join("appcache").join("librarycache");
    if let Ok(entries) = fs::read_dir(librarycache_dir) {
        for entry in entries.flatten() {
            let folder = entry.file_name().to_string_lossy().to_string();
            let digits: String = folder.chars().take_while(|c| c.is_ascii_digit()).collect();
            if digits.len() >= 3 {
                owned_ids.insert(digits);
            }
        }
    }

    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for (appid, name) in all_games {
        if installed_ids.contains(&appid)
            || !owned_ids.contains(&appid)
            || !seen.insert(appid.clone())
        {
            continue;
        }
        let pt = playtime_map.get(&appid);
        let (cdn_hero, cdn_logo, cdn_cover, cdn_icon) = steam_cdn_urls(&appid);
        let (loc_hero, loc_logo, loc_cover, loc_icon) = find_local_steam_art(&steam_path, &appid);
        out.push(Game {
            id: appid.clone(),
            appid: Some(appid),
            name,
            source: "steam".to_string(),
            size_on_disk: 0,
            last_played: pt.map(|p| p.last_played).unwrap_or(0),
            playtime_minutes: pt.map(|p| p.playtime_minutes).unwrap_or(0),
            playtime_2weeks_minutes: pt.map(|p| p.playtime_2weeks_minutes).unwrap_or(0),
            exe_path: None,
            install_dir: None,
            hero_url: loc_hero.unwrap_or(cdn_hero),
            logo_url: loc_logo.unwrap_or(cdn_logo),
            cover_url: loc_cover.unwrap_or(cdn_cover),
            icon_url: loc_icon.unwrap_or(cdn_icon),
            is_favorite: false,
            tag: "Uninstalled".to_string(),
        });
    }

    out
}

#[cfg(test)]
mod tests {
    #[cfg(not(target_os = "windows"))]
    #[test]
    fn test_library_folders_keep_unix_paths_and_dedupe() {
        let root = std::env::temp_dir().join(format!("game_launcher_steam_test_{}", std::process::id()));
        let steam = root.join("Steam");
        let extra = root.join("mnt/SteamLibrary");
        fs::create_dir_all(steam.join("steamapps")).unwrap();
        fs::create_dir_all(extra.join("steamapps")).unwrap();
        let vdf = format!(
            "\"libraryfolders\"\n{{\n\"0\"\n{{\n\"path\"\t\"{}\"\n}}\n\"1\"\n{{\n\"path\"\t\"{}\"\n}}\n}}\n",
            steam.display(),
            extra.display()
        );
        fs::write(steam.join("steamapps/libraryfolders.vdf"), vdf).unwrap();
        let libs = get_library_folders(&steam);
        let _ = fs::remove_dir_all(&root);
        assert_eq!(libs.len(), 2);
        assert!(libs.iter().any(|p| p.ends_with("mnt/SteamLibrary")));
    }

    use super::*;

    #[test]
    fn test_parse_loginusers_and_friends() {
        let login = r#"
"users"
{
	"76561198000000001"
	{
		"AccountName"		"olduser"
		"PersonaName"		"Old User"
		"MostRecent"		"0"
		"Timestamp"		"1700000000"
	}
	"76561198000000002"
	{
		"AccountName"		"mainuser"
		"PersonaName"		"Main Player"
		"MostRecent"		"1"
		"Timestamp"		"1750000000"
	}
}
"#;
        let acc = parse_loginusers_content(login).expect("active account");
        assert_eq!(acc.steam_id, "76561198000000002");
        assert_eq!(acc.persona_name, "Main Player");
        assert_eq!(acc.account_id, 76561198000000002 - STEAM_ID64_BASE);

        let localcfg = r#"
"UserLocalConfigStore"
{
	"friends"
	{
		"123456"
		{
			"name"		"FriendOne"
			"avatar"		"abcdef1234567890abcdef1234567890abcdef12"
		}
		"PersonaName"		"Ignored"
	}
}
"#;
        let friends = parse_localconfig_friends(localcfg, acc.account_id);
        assert_eq!(friends.len(), 1);
        assert_eq!(friends[0].persona_name, "FriendOne");
        assert_eq!(friends[0].steam_id, (STEAM_ID64_BASE + 123456).to_string());

        let playtime_cfg = r#"
"UserLocalConfigStore"
{
	"Software"
	{
		"Valve"
		{
			"Steam"
			{
				"apps"
				{
					"1091500"
					{
						"LastPlayed"		"1750000100"
						"Playtime"		"4520"
						"Playtime2Weeks"		"180"
					}
				}
			}
		}
	}
}
"#;
        let pt = parse_localconfig_playtime(playtime_cfg);
        let cp = pt.get("1091500").expect("playtime entry");
        assert_eq!(cp.playtime_minutes, 4520);
        assert_eq!(cp.playtime_2weeks_minutes, 180);
        assert_eq!(cp.last_played, 1750000100);
    }

    #[test]
    fn test_parse_gameprocess_log() {
        let log = r#"
[2026-12-05 21:53:07] AppID 3404260 adding PID 28668 as a tracked process "Pagoda.exe"
[2026-12-05 21:53:07] AppID 3404260 adding PID 41136 as a tracked process "PagodaSteam.exe"
[2026-12-05 22:16:08] AppID 3404260 no longer tracking PID 41136, exit code 0
[2026-12-05 22:16:08] Remove 3404260 from running list
[2026-12-05 22:16:15] AppID 3404260 adding PID 33688 as a tracked process "Pagoda.exe"
[2026-12-05 22:37:59] Remove 3404260 from running list
"#;
        let mut names = HashMap::new();
        names.insert("3404260".to_string(), "Dead as Disco".to_string());

        let analytics = parse_gameprocess_log(log, &names);
        assert_eq!(analytics.total_sessions, 2);
        // 23 mins + 21 mins = 44 mins
        assert_eq!(analytics.daily_totals.get("2026-12-05"), Some(&44));
        assert_eq!(
            analytics
                .game_daily_minutes
                .get("3404260")
                .and_then(|m| m.get("2026-12-05")),
            Some(&44)
        );
        // 2026-12-05 is Saturday (index 5 in Mon=0..Sun=6), hour 21/22 -> slot 3 (18h-00h)
        assert_eq!(analytics.hourly_matrix[3][5], 44);
        assert_eq!(analytics.recent_sessions[0].game_name, "Dead as Disco");
    }

    #[test]
    fn test_parse_gameprocess_log_resolves_uninstalled_steam_game_name() {
        let log = r#"
[2026-12-05 21:53:07] AppID 1091500 adding PID 28668 as a tracked process "Cyberpunk2077.exe"
[2026-12-05 21:57:07] Remove 1091500 from running list
"#;
        let analytics = parse_gameprocess_log(log, &HashMap::new());
        assert_eq!(analytics.recent_sessions[0].game_name, "Cyberpunk 2077");
    }

    #[test]
    fn test_parse_gameprocess_log_deduplicates_overlapping_log_files() {
        let log = r#"
[2026-12-05 21:53:07] AppID 3404260 adding PID 28668 as a tracked process "Pagoda.exe"
[2026-12-05 22:16:08] Remove 3404260 from running list
"#;
        let duplicated_logs = format!("{log}\n{log}");
        let mut names = HashMap::new();
        names.insert("3404260".to_string(), "Dead as Disco".to_string());

        let analytics = parse_gameprocess_log(&duplicated_logs, &names);
        assert_eq!(analytics.total_sessions, 1);
        assert_eq!(analytics.daily_totals.get("2026-12-05"), Some(&23));
    }

    #[test]
    fn test_find_local_steam_art_resolves_nested_and_ignores_blur() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_steam = std::env::temp_dir().join(format!("steam_art_test_{stamp}"));
        let nested = temp_steam
            .join("appcache")
            .join("librarycache")
            .join("3241660")
            .join("hash123");
        fs::create_dir_all(&nested).unwrap();

        fs::write(nested.join("library_hero_blur.jpg"), b"blur").unwrap();
        fs::write(nested.join("library_hero.jpg"), b"hero").unwrap();
        fs::write(nested.join("logo.png"), b"logo").unwrap();
        fs::write(nested.join("library_capsule.jpg"), b"cap").unwrap();
        fs::write(nested.join("library_600x900.jpg"), b"600").unwrap();
        fs::write(nested.join("library_header.jpg"), b"hdr").unwrap();

        let (hero, logo, cover, icon) = find_local_steam_art(&temp_steam, "3241660");
        assert!(hero.as_deref().unwrap().ends_with("library_hero.jpg"));
        assert!(logo.as_deref().unwrap().ends_with("logo.png"));
        assert!(cover.as_deref().unwrap().ends_with("library_600x900.jpg"));
        assert!(icon.as_deref().unwrap().ends_with("library_header.jpg"));

        let _ = fs::remove_dir_all(&temp_steam);
    }
}
