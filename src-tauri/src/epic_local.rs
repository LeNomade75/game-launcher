use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
#[cfg(target_os = "windows")]
use winreg::enums::HKEY_LOCAL_MACHINE;
#[cfg(target_os = "windows")]
use winreg::RegKey;

use crate::models::{Game, GameDetails};

#[derive(Debug, Clone, Default)]
pub struct EpicCatalogEntry {
    pub description: String,
    pub developer: String,
    pub release_date: String,
    pub hero_url: String,
    pub logo_url: String,
    pub cover_url: String,
    pub icon_url: String,
    pub screenshots: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct EpicManifest {
    #[serde(rename = "DisplayName")]
    pub display_name: String,
    #[serde(rename = "AppName")]
    pub app_name: String,
    #[serde(rename = "CatalogNamespace")]
    pub catalog_namespace: String,
    #[serde(rename = "CatalogItemId")]
    pub catalog_item_id: String,
    #[serde(rename = "InstallLocation")]
    pub install_location: String,
    #[serde(rename = "LaunchExecutable")]
    pub launch_executable: String,
    #[serde(rename = "LaunchCommand")]
    pub launch_command: String,
    #[serde(rename = "bCanRunOffline")]
    pub b_can_run_offline: bool,
    #[serde(rename = "InstallSize")]
    pub install_size: u64,
    #[serde(rename = "bIsIncompleteInstall")]
    pub b_is_incomplete_install: bool,
    #[serde(rename = "MainGameAppName")]
    pub main_game_app_name: String,
    #[serde(rename = "AppCategories")]
    pub app_categories: Vec<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawCatalogKeyImage {
    #[serde(rename = "type")]
    kind: String,
    url: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawCatalogReleaseInfo {
    app_id: String,
    date_added: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct RawCatalogItem {
    id: String,
    description: String,
    long_description: String,
    developer: String,
    key_images: Vec<RawCatalogKeyImage>,
    release_info: Vec<RawCatalogReleaseInfo>,
}

#[cfg(target_os = "windows")]
pub fn detect_epic_data_path() -> Option<PathBuf> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let subkeys = [
        "SOFTWARE\\Epic Games\\EpicGamesLauncher",
        "SOFTWARE\\WOW6432Node\\Epic Games\\EpicGamesLauncher",
    ];

    let mut fallback_dir: Option<PathBuf> = None;

    for subkey in subkeys {
        if let Ok(key) = hklm.open_subkey(subkey) {
            if let Ok(raw) = key.get_value::<String, _>("AppDataPath") {
                let normalized = raw.replace('/', "\\").trim().to_string();
                if !normalized.is_empty() {
                    let candidate = PathBuf::from(normalized);
                    if candidate.join("Manifests").exists() {
                        return Some(candidate);
                    }
                    if fallback_dir.is_none() && candidate.exists() {
                        fallback_dir = Some(candidate);
                    }
                }
            }
        }
    }

    if let Ok(program_data) = std::env::var("PROGRAMDATA") {
        let candidate = PathBuf::from(program_data)
            .join("Epic")
            .join("EpicGamesLauncher")
            .join("Data");
        if candidate.join("Manifests").exists() {
            return Some(candidate);
        }
        if fallback_dir.is_none() && candidate.exists() {
            fallback_dir = Some(candidate);
        }
    }

    let fallback = PathBuf::from("C:\\ProgramData\\Epic\\EpicGamesLauncher\\Data");
    if fallback.join("Manifests").exists() {
        Some(fallback)
    } else if fallback.exists() {
        Some(fallback)
    } else {
        fallback_dir
    }
}

#[cfg(not(target_os = "windows"))]
pub fn detect_epic_data_path() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        let candidate = home.join("Library/Application Support/Epic/EpicGamesLauncher/Data");
        if candidate.join("Manifests").exists() || candidate.exists() {
            return Some(candidate);
        }
    }
    None
}

pub fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity((input.len() * 3) / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;

    for byte in input.bytes() {
        if byte.is_ascii_whitespace() {
            continue;
        }
        if byte == b'=' {
            break;
        }
        let val: u32 = match byte {
            b'A'..=b'Z' => (byte - b'A') as u32,
            b'a'..=b'z' => (byte - b'a' + 26) as u32,
            b'0'..=b'9' => (byte - b'0' + 52) as u32,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        buf = (buf << 6) | val;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }

    Some(out)
}

/// Returns the release date as ISO `YYYY-MM-DD`; the UI formats it in the
/// user's language.
fn format_epic_release_date(raw: &str) -> String {
    let date_part = raw.trim().get(..10).unwrap_or("");
    let mut parts = date_part.split('-');
    let (Some(y), Some(m), Some(d)) = (parts.next(), parts.next(), parts.next()) else {
        return String::new();
    };
    let (Ok(year), Ok(month), Ok(day)) = (y.parse::<u32>(), m.parse::<u32>(), d.parse::<u32>()) else {
        return String::new();
    };
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return String::new();
    }
    format!("{year:04}-{month:02}-{day:02}")
}

fn pick_key_image(images: &[RawCatalogKeyImage], priorities: &[&str]) -> String {
    for target in priorities {
        if let Some(found) = images.iter().find(|img| {
            img.kind.eq_ignore_ascii_case(target) && !img.url.trim().is_empty()
        }) {
            return found.url.trim().to_string();
        }
    }
    String::new()
}

pub fn parse_epic_catalog_json(raw_json: &[u8]) -> HashMap<String, EpicCatalogEntry> {
    let mut map = HashMap::new();
    let Ok(items) = serde_json::from_slice::<Vec<RawCatalogItem>>(raw_json) else {
        return map;
    };

    for item in items {
        let id = item.id.trim().to_string();
        if id.is_empty() {
            continue;
        }

        let hero_url = pick_key_image(
            &item.key_images,
            &[
                "DieselGameBox",
                "OfferImageWide",
                "Featured",
                "DieselGameBoxTall",
            ],
        );
        let cover_url = pick_key_image(
            &item.key_images,
            &["DieselGameBoxTall", "OfferImageTall", "DieselGameBox"],
        );
        let logo_url = pick_key_image(&item.key_images, &["DieselGameBoxLogo"]);
        let icon_url = pick_key_image(
            &item.key_images,
            &[
                "AndroidIcon",
                "Featured",
                "DieselGameBoxTall",
                "DieselGameBox",
            ],
        );

        let mut screenshots = Vec::new();
        let mut seen_urls = HashSet::new();
        for kind in [
            "DieselGameBox",
            "OfferImageWide",
            "Featured",
            "DieselStoreFrontWide",
            "TakeoverWide",
            "Thumbnail",
        ] {
            for img in &item.key_images {
                if screenshots.len() >= 8 {
                    break;
                }
                let u = img.url.trim();
                if !u.is_empty()
                    && img.kind.eq_ignore_ascii_case(kind)
                    && seen_urls.insert(u.to_string())
                {
                    screenshots.push(u.to_string());
                }
            }
        }
        // Only fall back to non-portrait/non-icon images if no widescreen art was found
        if screenshots.is_empty() {
            for img in &item.key_images {
                let u = img.url.trim();
                let k_lower = img.kind.trim().to_ascii_lowercase();
                if k_lower == "androidicon"
                    || k_lower == "dieselgameboxlogo"
                    || k_lower == "dieselgameboxtall"
                    || k_lower == "offerimagetall"
                {
                    continue;
                }
                if screenshots.len() >= 8 {
                    break;
                }
                if !u.is_empty() && seen_urls.insert(u.to_string()) {
                    screenshots.push(u.to_string());
                }
            }
        }

        let description = if !item.description.trim().is_empty() {
            item.description.trim().to_string()
        } else {
            item.long_description.trim().to_string()
        };

        let release_date = item
            .release_info
            .first()
            .map(|r| format_epic_release_date(&r.date_added))
            .unwrap_or_default();

        let entry = EpicCatalogEntry {
            description,
            developer: item.developer.trim().to_string(),
            release_date,
            hero_url,
            logo_url,
            cover_url,
            icon_url,
            screenshots,
        };

        for rel in &item.release_info {
            let app_id = rel.app_id.trim();
            if !app_id.is_empty() {
                map.insert(format!("app:{app_id}"), entry.clone());
                map.insert(
                    format!("app:{}", app_id.to_ascii_lowercase()),
                    entry.clone(),
                );
            }
        }
        map.insert(id.to_ascii_lowercase(), entry.clone());
        map.insert(id, entry);
    }

    map
}

pub fn load_epic_catalog(data_path: &Path) -> HashMap<String, EpicCatalogEntry> {
    let cache_path = data_path.join("Catalog").join("catcache.bin");
    let Ok(encoded) = fs::read_to_string(cache_path) else {
        return HashMap::new();
    };
    let Some(decoded) = decode_base64(&encoded) else {
        return HashMap::new();
    };
    parse_epic_catalog_json(&decoded)
}

fn should_exclude_manifest(m: &EpicManifest) -> bool {
    if m.b_is_incomplete_install {
        return true;
    }
    let app_name = m.app_name.trim();
    let display_name = m.display_name.trim();
    if app_name.is_empty() || display_name.is_empty() {
        return true;
    }
    if m.catalog_namespace.trim().eq_ignore_ascii_case("ue") {
        return true;
    }
    let main_app = m.main_game_app_name.trim();
    if !main_app.is_empty() && !main_app.eq_ignore_ascii_case(app_name) {
        return true;
    }

    if !m.app_categories.is_empty() {
        let mut has_games = false;
        for cat in &m.app_categories {
            let lower = cat.trim().to_ascii_lowercase();
            if lower.starts_with("engines")
                || lower.starts_with("plugins")
                || matches!(lower.as_str(), "hidden" | "mods" | "editors" | "assets")
            {
                return true;
            }
            if lower == "games" {
                has_games = true;
            }
        }
        // Only exclude if it lacks both "games" category AND a launchable executable
        if !has_games && m.launch_executable.trim().is_empty() {
            return true;
        }
    }

    false
}

pub fn parse_epic_manifests(
    manifests: &[EpicManifest],
    catalog: &HashMap<String, EpicCatalogEntry>,
    verify_disk: bool,
) -> Vec<Game> {
    // Pass 1: accumulate DLC/content pack sizes onto their main game's AppName
    let mut dlc_sizes: HashMap<String, u64> = HashMap::new();
    for m in manifests {
        if m.b_is_incomplete_install {
            continue;
        }
        let main_app = m.main_game_app_name.trim();
        let app_name = m.app_name.trim();
        if !main_app.is_empty() && !main_app.eq_ignore_ascii_case(app_name) {
            *dlc_sizes.entry(main_app.to_ascii_lowercase()).or_insert(0) += m.install_size;
        }
    }

    // Pass 2: keep playable games only
    let mut games = Vec::new();
    let mut seen_apps = HashSet::new();

    for m in manifests {
        if should_exclude_manifest(m) {
            continue;
        }

        let app_name = m.app_name.trim().to_string();
        let app_key = app_name.to_ascii_lowercase();
        let install_loc = m.install_location.trim().replace('/', "\\");
        if verify_disk && (install_loc.is_empty() || !Path::new(&install_loc).exists()) {
            continue;
        }
        if !seen_apps.insert(app_key.clone()) {
            continue;
        }

        let item_id = m.catalog_item_id.trim();
        let cat_entry = catalog
            .get(item_id)
            .or_else(|| catalog.get(&item_id.to_ascii_lowercase()))
            .or_else(|| catalog.get(&format!("app:{app_name}")))
            .or_else(|| catalog.get(&format!("app:{app_key}")));

        let exe_path = {
            let launch = m.launch_executable.trim().replace('/', "\\");
            if launch.is_empty() || install_loc.is_empty() {
                None
            } else {
                Some(
                    Path::new(&install_loc)
                        .join(launch)
                        .to_string_lossy()
                        .to_string(),
                )
            }
        };

        let size_on_disk = m
            .install_size
            .saturating_add(dlc_sizes.get(&app_key).copied().unwrap_or(0));

        games.push(Game {
            id: format!("epic_{app_name}"),
            appid: Some(format!(
                "{}:{}:{}",
                m.catalog_namespace.trim(),
                item_id,
                app_name
            )),
            name: m.display_name.trim().to_string(),
            source: "epic".to_string(),
            size_on_disk,
            last_played: 0,
            playtime_minutes: 0,
            playtime_2weeks_minutes: 0,
            exe_path,
            install_dir: if install_loc.is_empty() {
                None
            } else {
                Some(install_loc)
            },
            hero_url: cat_entry.map(|c| c.hero_url.clone()).unwrap_or_default(),
            logo_url: cat_entry.map(|c| c.logo_url.clone()).unwrap_or_default(),
            cover_url: cat_entry.map(|c| c.cover_url.clone()).unwrap_or_default(),
            icon_url: cat_entry.map(|c| c.icon_url.clone()).unwrap_or_default(),
            is_favorite: false,
            tag: "Epic".to_string(),
        });
    }

    games
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct LauncherInstalledFile {
    installation_list: Vec<LauncherInstalledEntry>,
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "PascalCase", default)]
struct LauncherInstalledEntry {
    install_location: String,
    namespace_id: String,
    item_id: String,
    artifact_id: String,
    app_name: String,
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
fn load_launcher_installed_fallback(
    games: &mut Vec<Game>,
    catalog: &HashMap<String, EpicCatalogEntry>,
) {
    let mut seen: HashSet<String> = games.iter().map(|g| g.id.to_ascii_lowercase()).collect();
    #[cfg(target_os = "windows")]
    let dat_paths = {
        let program_data =
            std::env::var("PROGRAMDATA").unwrap_or_else(|_| r"C:\ProgramData".to_string());
        vec![
            PathBuf::from(&program_data)
                .join("Epic")
                .join("UnrealEngineLauncher")
                .join("LauncherInstalled.dat"),
            PathBuf::from(r"C:\ProgramData\Epic\UnrealEngineLauncher\LauncherInstalled.dat"),
        ]
    };
    #[cfg(target_os = "macos")]
    let dat_paths: Vec<PathBuf> = std::env::var_os("HOME")
        .map(|home| {
            vec![PathBuf::from(home)
                .join("Library/Application Support/Epic/UnrealEngineLauncher/LauncherInstalled.dat")]
        })
        .unwrap_or_default();

    for dat_path in dat_paths {
        let Ok(raw) = fs::read(&dat_path) else {
            continue;
        };
        let Ok(parsed) = serde_json::from_slice::<LauncherInstalledFile>(&raw) else {
            continue;
        };
        for entry in parsed.installation_list {
            let app_name = entry.app_name.trim().to_string();
            let ns = entry.namespace_id.trim();
            #[cfg(target_os = "windows")]
            let install_loc = entry.install_location.trim().replace('/', "\\");
            #[cfg(target_os = "macos")]
            let install_loc = entry.install_location.trim().to_string();
            #[cfg(not(target_os = "windows"))]
            let install_loc = entry.install_location.trim().to_string();
            if app_name.is_empty()
                || ns.eq_ignore_ascii_case("ue")
                || install_loc.is_empty()
                || !Path::new(&install_loc).exists()
            {
                continue;
            }
            let id = format!("epic_{app_name}");
            if !seen.insert(id.to_ascii_lowercase()) {
                continue;
            }
            let item_id = entry.item_id.trim();
            let app_key = app_name.to_ascii_lowercase();
            let cat_entry = catalog
                .get(item_id)
                .or_else(|| catalog.get(&item_id.to_ascii_lowercase()))
                .or_else(|| catalog.get(&format!("app:{app_name}")))
                .or_else(|| catalog.get(&format!("app:{app_key}")));
            let display_name = Path::new(&install_loc)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| {
                    if !entry.artifact_id.trim().is_empty() {
                        entry.artifact_id.trim().to_string()
                    } else {
                        app_name.clone()
                    }
                });

            games.push(Game {
                id,
                appid: Some(format!("{ns}:{item_id}:{app_name}")),
                name: display_name,
                source: "epic".to_string(),
                size_on_disk: 0,
                last_played: 0,
                playtime_minutes: 0,
                playtime_2weeks_minutes: 0,
                exe_path: None,
                install_dir: Some(install_loc),
                hero_url: cat_entry.map(|c| c.hero_url.clone()).unwrap_or_default(),
                logo_url: cat_entry.map(|c| c.logo_url.clone()).unwrap_or_default(),
                cover_url: cat_entry.map(|c| c.cover_url.clone()).unwrap_or_default(),
                icon_url: cat_entry.map(|c| c.icon_url.clone()).unwrap_or_default(),
                is_favorite: false,
                tag: "Epic".to_string(),
            });
        }
    }
}

pub fn scan_epic_games() -> Vec<Game> {
    let mut games = scan_epic_launcher_games();
    let mut seen: HashSet<String> = games.iter().map(|g| g.id.clone()).collect();
    games.extend(
        scan_legendary_games()
            .into_iter()
            .filter(|game| seen.insert(game.id.clone())),
    );
    games
}

fn scan_epic_launcher_games() -> Vec<Game> {
    #[cfg(target_os = "linux")]
    if detect_epic_data_path().is_none() {
        let mut games = scan_native_linux_games();
        let known: HashSet<String> = games.iter().map(|g| g.id.clone()).collect();
        games.extend(
            crate::heroic_local::scan_heroic_epic_games()
                .into_iter()
                .filter(|g| !known.contains(&g.id)),
        );
        return games;
    }
    let mut games = Vec::new();
    let data_path = detect_epic_data_path();
    let catalog = data_path
        .as_deref()
        .map(load_epic_catalog)
        .unwrap_or_default();

    if let Some(data_path) = data_path {
        let manifests_dir = data_path.join("Manifests");
        if let Ok(entries) = fs::read_dir(&manifests_dir) {
            let mut manifests = Vec::new();
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("item") {
                    continue;
                }
                let Ok(raw) = fs::read(&path) else {
                    continue;
                };
                if let Ok(manifest) = serde_json::from_slice::<EpicManifest>(&raw) {
                    manifests.push(manifest);
                }
            }
            games = parse_epic_manifests(&manifests, &catalog, true);
        }
    }

    #[cfg(any(target_os = "windows", target_os = "macos"))]
    load_launcher_installed_fallback(&mut games, &catalog);

    games
}

/// Data dir of the native Epic Games Launcher for Linux (AppImage).
#[cfg(target_os = "linux")]
pub fn native_linux_dir() -> Option<PathBuf> {
    let dir = crate::platform::xdg_data_home()?.join("com.epicgames.eglv2");
    dir.join("installations.jsonl").is_file().then_some(dir)
}

#[cfg(target_os = "linux")]
fn load_native_linux_catalog(dir: &Path) -> HashMap<String, EpicCatalogEntry> {
    fs::read(dir.join("cache/prod/catalog-cache.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<serde_json::Value>(&bytes).ok())
        .and_then(|value| value.get("items").and_then(|items| items.as_object()).cloned())
        .map(|items| {
            let list: Vec<serde_json::Value> = items
                .into_values()
                .filter_map(|entry| entry.get("item").cloned())
                .collect();
            parse_epic_catalog_json(&serde_json::to_vec(&list).unwrap_or_default())
        })
        .unwrap_or_default()
}

#[cfg(target_os = "linux")]
fn latest_native_install_records(raw: &str) -> Vec<(String, serde_json::Value)> {
    let mut latest: Vec<(String, serde_json::Value)> = Vec::new();
    for line in raw.lines() {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        let Some(id) = value.get("installationId").and_then(|item| item.as_str()) else {
            continue;
        };
        match latest.iter_mut().find(|(existing, _)| existing == id) {
            Some(slot) => slot.1 = value,
            None => latest.push((id.to_string(), value)),
        }
    }
    latest
}

/// Games installed by the native Linux launcher. `installations.jsonl` is an
/// append-only log: the last record per installation wins.
#[cfg(target_os = "linux")]
fn scan_native_linux_games() -> Vec<Game> {
    let Some(dir) = native_linux_dir() else {
        return Vec::new();
    };
    let Ok(raw) = fs::read_to_string(dir.join("installations.jsonl")) else {
        return Vec::new();
    };
    let latest = latest_native_install_records(&raw);

    let cache = dir.join("cache/prod");
    let catalog = load_native_linux_catalog(&dir);
    let mut titles: HashMap<String, String> = HashMap::new();
    if let Ok(accounts) = fs::read_dir(cache.join("account")) {
        for acc in accounts.flatten() {
            let Ok(b) = fs::read(acc.path().join("library-cache.json")) else {
                continue;
            };
            let Ok(v) = serde_json::from_slice::<serde_json::Value>(&b) else {
                continue;
            };
            for it in v.get("items").and_then(|i| i.as_array()).into_iter().flatten() {
                if let (Some(app), Some(t)) = (
                    it.pointer("/appId/appName").and_then(|x| x.as_str()),
                    it.get("title").and_then(|x| x.as_str()),
                ) {
                    titles.insert(app.to_string(), t.to_string());
                }
            }
        }
    }

    let product_art = fs::read(cache.join("product-art-cache.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .and_then(|v| v.get("entries").cloned());

    let text = |v: &serde_json::Value, k: &str| {
        v.get(k).and_then(|x| x.as_str()).unwrap_or("").trim().to_string()
    };
    let mut games = Vec::new();
    for (id, v) in latest.iter().map(|(k, v)| (k.as_str(), v)) {
        let (install, app, namespace, item_id) = (
            text(v, "dir"),
            text(v, "artifactId"),
            text(v, "namespace"),
            text(v, "itemId"),
        );
        let complete = v.get("complete").and_then(|x| x.as_bool()).unwrap_or(false);
        let has_version = !text(v, "version").is_empty();
        if app.is_empty() || install.is_empty() || !(complete || has_version) {
            continue;
        }
        if !Path::new(&install).exists() {
            continue;
        }
        let size = fs::read(dir.join("cache/manifest-summaries").join(format!("{id}.json")))
            .ok()
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
            .and_then(|s| s.get("installSize").and_then(|x| x.as_u64()))
            .unwrap_or(0);
        let launch = text(v, "launchExecutable");
        let exe = (!launch.is_empty())
            .then(|| Path::new(&install).join(launch).to_string_lossy().to_string())
            .filter(|p| Path::new(p).exists());
        let cat = catalog
            .get(&item_id)
            .or_else(|| catalog.get(&item_id.to_ascii_lowercase()));
        let name = titles.get(&app).cloned().unwrap_or_else(|| app.clone());
        let art = product_art.as_ref().and_then(|e| {
            let slug: String = name
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .map(|c| c.to_ascii_lowercase())
                .collect();
            e.as_object()?
                .iter()
                .find(|(k, _)| k.rsplit(':').next().map(|s| s.replace('-', "")) == Some(slug.clone()))
                .and_then(|(_, v)| v.get("art").cloned())
        });
        let art_url = |k: &str| art.as_ref().and_then(|a| a.get(k)).and_then(|x| x.as_str()).unwrap_or("").to_string();
        let pick = |c: Option<&String>, fallback: String| match c {
            Some(c) if !c.is_empty() => c.clone(),
            _ => fallback,
        };
        games.push(Game {
            id: format!("epic_{app}"),
            appid: Some(format!("{namespace}:{item_id}:{app}")),
            name,
            source: "epic".to_string(),
            size_on_disk: size,
            last_played: 0,
            playtime_minutes: 0,
            playtime_2weeks_minutes: 0,
            exe_path: exe,
            install_dir: Some(install),
            hero_url: pick(cat.map(|c| &c.hero_url), art_url("landscapeUrl")),
            logo_url: pick(cat.map(|c| &c.logo_url), art_url("logoUrl")),
            cover_url: pick(cat.map(|c| &c.cover_url), art_url("portraitUrl")),
            icon_url: pick(cat.map(|c| &c.icon_url), art_url("portraitUrl")),
            is_favorite: false,
            tag: "Epic".to_string(),
        });
    }
    games
}


/// Data dir of the native Epic Games Launcher for Linux (AppImage).
#[cfg(target_os = "linux")]
pub fn native_linux_dir() -> Option<PathBuf> {
    let dir = crate::platform::xdg_data_home()?.join("com.epicgames.eglv2");
    dir.join("installations.jsonl").is_file().then_some(dir)
}

/// Games installed by the native Linux launcher. `installations.jsonl` is an
/// append-only log: the last record per installation wins.
#[cfg(target_os = "linux")]
fn scan_native_linux_games() -> Vec<Game> {
    let Some(dir) = native_linux_dir() else {
        return Vec::new();
    };
    let Ok(raw) = fs::read_to_string(dir.join("installations.jsonl")) else {
        return Vec::new();
    };
    let mut latest: Vec<(String, serde_json::Value)> = Vec::new();
    for line in raw.lines() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        let Some(id) = v.get("installationId").and_then(|x| x.as_str()) else {
            continue;
        };
        match latest.iter_mut().find(|(k, _)| k == id) {
            Some(slot) => slot.1 = v,
            None => latest.push((id.to_string(), v)),
        }
    }

    let cache = dir.join("cache/prod");
    let catalog = fs::read(cache.join("catalog-cache.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .and_then(|v| v.get("items").and_then(|i| i.as_object()).cloned())
        .map(|items| {
            let list: Vec<serde_json::Value> = items
                .into_values()
                .filter_map(|i| i.get("item").cloned())
                .collect();
            parse_epic_catalog_json(&serde_json::to_vec(&list).unwrap_or_default())
        })
        .unwrap_or_default();
    let mut titles: HashMap<String, String> = HashMap::new();
    if let Ok(accounts) = fs::read_dir(cache.join("account")) {
        for acc in accounts.flatten() {
            let Ok(b) = fs::read(acc.path().join("library-cache.json")) else {
                continue;
            };
            let Ok(v) = serde_json::from_slice::<serde_json::Value>(&b) else {
                continue;
            };
            for it in v.get("items").and_then(|i| i.as_array()).into_iter().flatten() {
                if let (Some(app), Some(t)) = (
                    it.pointer("/appId/appName").and_then(|x| x.as_str()),
                    it.get("title").and_then(|x| x.as_str()),
                ) {
                    titles.insert(app.to_string(), t.to_string());
                }
            }
        }
    }

    let product_art = fs::read(cache.join("product-art-cache.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .and_then(|v| v.get("entries").cloned());

    let text = |v: &serde_json::Value, k: &str| {
        v.get(k).and_then(|x| x.as_str()).unwrap_or("").trim().to_string()
    };
    let mut games = Vec::new();
    for (id, v) in latest.iter().map(|(k, v)| (k.as_str(), v)) {
        let (install, app, namespace, item_id) = (
            text(v, "dir"),
            text(v, "artifactId"),
            text(v, "namespace"),
            text(v, "itemId"),
        );
        let complete = v.get("complete").and_then(|x| x.as_bool()).unwrap_or(false);
        let has_version = !text(v, "version").is_empty();
        if app.is_empty() || install.is_empty() || !(complete || has_version) {
            continue;
        }
        if !Path::new(&install).exists() {
            continue;
        }
        let size = fs::read(dir.join("cache/manifest-summaries").join(format!("{id}.json")))
            .ok()
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
            .and_then(|s| s.get("installSize").and_then(|x| x.as_u64()))
            .unwrap_or(0);
        let launch = text(v, "launchExecutable");
        let exe = (!launch.is_empty())
            .then(|| Path::new(&install).join(launch).to_string_lossy().to_string())
            .filter(|p| Path::new(p).exists());
        let cat = catalog
            .get(&item_id)
            .or_else(|| catalog.get(&item_id.to_ascii_lowercase()));
        let name = titles.get(&app).cloned().unwrap_or_else(|| app.clone());
        let art = product_art.as_ref().and_then(|e| {
            let slug: String = name
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .map(|c| c.to_ascii_lowercase())
                .collect();
            e.as_object()?
                .iter()
                .find(|(k, _)| k.rsplit(':').next().map(|s| s.replace('-', "")) == Some(slug.clone()))
                .and_then(|(_, v)| v.get("art").cloned())
        });
        let art_url = |k: &str| art.as_ref().and_then(|a| a.get(k)).and_then(|x| x.as_str()).unwrap_or("").to_string();
        let pick = |c: Option<&String>, fallback: String| match c {
            Some(c) if !c.is_empty() => c.clone(),
            _ => fallback,
        };
        games.push(Game {
            id: format!("epic_{app}"),
            appid: Some(format!("{namespace}:{item_id}:{app}")),
            name,
            source: "epic".to_string(),
            size_on_disk: size,
            last_played: 0,
            playtime_minutes: 0,
            playtime_2weeks_minutes: 0,
            exe_path: exe,
            install_dir: Some(install),
            hero_url: pick(cat.map(|c| &c.hero_url), art_url("landscapeUrl")),
            logo_url: pick(cat.map(|c| &c.logo_url), art_url("logoUrl")),
            cover_url: pick(cat.map(|c| &c.cover_url), art_url("portraitUrl")),
            icon_url: pick(cat.map(|c| &c.icon_url), art_url("portraitUrl")),
            is_favorite: false,
            tag: "Epic".to_string(),
        });
    }
    games
}

pub fn epic_launch_uri(appid: &str) -> String {
    let encoded = appid.trim().replace(':', "%3A");
    format!("com.epicgames.launcher://apps/{encoded}?action=launch&silent=true")
}

pub fn split_launch_args(cmd: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;

    for ch in cmd.chars() {
        match quote {
            Some(q) if ch == q => {
                quote = None;
            }
            Some(_) => current.push(ch),
            None if ch == '"' || ch == '\'' => {
                quote = Some(ch);
            }
            None if ch.is_whitespace() => {
                if !current.is_empty() {
                    args.push(std::mem::take(&mut current));
                }
            }
            None => current.push(ch),
        }
    }
    if !current.is_empty() {
        args.push(current);
    }
    args
}

pub fn requires_epic_launcher_auth(app_name: &str, namespace: &str, display_name: &str) -> bool {
    let ns = namespace.trim().to_ascii_lowercase();
    let app = app_name.trim().to_ascii_lowercase();
    let disp = display_name.trim().to_ascii_lowercase();
    ns == "fn"
        || app == "fortnite"
        || app == "sugar"
        || disp.contains("fortnite")
        || disp.contains("rocket league")
        || disp.contains("fall guys")
}

pub fn find_epic_direct_launch(game_id: &str) -> Option<(PathBuf, PathBuf, Vec<String>)> {
    let data_path = detect_epic_data_path()?;
    let manifests_dir = data_path.join("Manifests");
    let entries = fs::read_dir(&manifests_dir).ok()?;

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("item") {
            continue;
        }
        let Ok(raw) = fs::read(&path) else {
            continue;
        };
        let Ok(m) = serde_json::from_slice::<EpicManifest>(&raw) else {
            continue;
        };
        if should_exclude_manifest(&m) {
            continue;
        }
        if format!("epic_{}", m.app_name.trim()) != game_id {
            continue;
        }
        if requires_epic_launcher_auth(&m.app_name, &m.catalog_namespace, &m.display_name)
            && !m.b_can_run_offline
        {
            return None;
        }
        let install_loc = m.install_location.trim().replace('/', "\\");
        let launch_exe = m.launch_executable.trim().replace('/', "\\");
        if install_loc.is_empty() || launch_exe.is_empty() {
            return None;
        }
        let install_dir = PathBuf::from(&install_loc);
        let exe_path = install_dir.join(&launch_exe);
        if exe_path.exists() {
            return Some((exe_path, install_dir, split_launch_args(&m.launch_command)));
        }
        return None;
    }

    None
}

pub fn epic_known_process_names(game_name: &str) -> &'static [&'static str] {
    let lower = game_name.trim().to_ascii_lowercase();
    if lower.contains("valorant") {
        &["valorant-win64-shipping.exe"]
    } else if lower.contains("fortnite") {
        &["fortniteclient-win64-shipping.exe"]
    } else if lower.contains("rocket league") {
        &["rocketleague.exe"]
    } else if lower.contains("fall guys") {
        &["fallguys_client_game.exe"]
    } else if lower.contains("genshin") {
        &["genshinimpact.exe"]
    } else if lower.contains("grand theft auto v") || lower.contains("gta v") {
        &["gta5.exe", "gta5_enhanced.exe"]
    } else if lower.contains("dead by daylight") {
        &["deadbydaylight-win64-shipping.exe"]
    } else {
        &[]
    }
}

pub fn is_ignored_epic_helper_process(proc_name_lower: &str) -> bool {
    matches!(
        proc_name_lower,
        "epicgameslauncher.exe"
            | "epicwebhelper.exe"
            | "unrealcefsubprocess.exe"
            | "crashreportclient.exe"
            | "easyanticheat_eos.exe"
            | "easyanticheat.exe"
            | "eosoverlayrenderer-win64-shipping.exe"
            | "eosoverlayrenderer-win32-shipping.exe"
    )
}

pub fn build_epic_game_details(
    appid: &str,
    catalog: &HashMap<String, EpicCatalogEntry>,
) -> Option<GameDetails> {
    let clean = appid.trim();
    if clean.is_empty() {
        return None;
    }

    let entry = if clean.contains(':') {
        let mut parts = clean.split(':');
        let _ns = parts.next();
        let item_id = parts.next().unwrap_or("");
        let app_name = parts.next().unwrap_or("");
        catalog
            .get(item_id)
            .or_else(|| catalog.get(&item_id.to_ascii_lowercase()))
            .or_else(|| catalog.get(&format!("app:{app_name}")))
            .or_else(|| catalog.get(&format!("app:{}", app_name.to_ascii_lowercase())))
    } else {
        let stripped = clean.strip_prefix("epic_").unwrap_or(clean);
        catalog
            .get(stripped)
            .or_else(|| catalog.get(&format!("app:{stripped}")))
            .or_else(|| catalog.get(&format!("app:{}", stripped.to_ascii_lowercase())))
    }?;

    let developers = if entry.developer.is_empty() {
        Vec::new()
    } else {
        vec![entry.developer.clone()]
    };

    let header_image = if !entry.hero_url.is_empty() {
        entry.hero_url.clone()
    } else {
        entry.cover_url.clone()
    };

    Some(GameDetails {
        appid: clean.to_string(),
        short_description: entry.description.clone(),
        developers,
        publishers: vec!["Epic Games Store".to_string()],
        release_date: entry.release_date.clone(),
        genres: vec!["Epic Games".to_string()],
        metacritic_score: None,
        screenshots: entry.screenshots.clone(),
        header_image,
    })
}

pub fn get_epic_game_details(appid: &str) -> Option<GameDetails> {
    if let Some(data_path) = detect_epic_data_path() {
        let catalog = load_epic_catalog(&data_path);
        if let Some(details) = build_epic_game_details(appid, &catalog) {
            return Some(details);
        }
    }

    #[cfg(target_os = "linux")]
    if let Some(dir) = native_linux_dir() {
        if let Some(details) = build_epic_game_details(appid, &load_native_linux_catalog(&dir)) {
            return Some(details);
        }
    }

    // Heroic and standalone Legendary share the Legendary metadata format.
    get_legendary_game_details(appid)
}

/* -------------------------------------------------------------------------
   Linux: Epic Games through Heroic Games Launcher / Legendary
   -------------------------------------------------------------------------
   There is no native Epic Games Launcher on Linux. Heroic (native or Flatpak)
   and the standalone `legendary` CLI both keep Legendary's data layout:
     <config>/installed.json          installed games
     <config>/metadata/<app>.json      catalog item (art, description, ids)
   Heroic also records playtime in heroic/store/timestamp.json.
*/

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegendaryOrigin {
    HeroicNative,
    HeroicFlatpak,
    Legendary,
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
#[derive(Debug, Clone)]
pub struct LegendarySource {
    pub origin: LegendaryOrigin,
    /// Legendary config dir (contains installed.json).
    pub config_dir: PathBuf,
    /// Heroic config root (contains store/timestamp.json), if any.
    pub heroic_dir: Option<PathBuf>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct LegendaryInstalled {
    pub app_name: String,
    pub title: String,
    pub install_path: String,
    pub executable: String,
    pub launch_parameters: String,
    pub install_size: u64,
    pub is_dlc: bool,
    pub can_run_offline: bool,
    pub platform: String,
}

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct LegendaryMetadataFile {
    app_name: String,
    metadata: serde_json::Value,
}

#[cfg(target_os = "linux")]
pub fn legendary_sources() -> Vec<LegendarySource> {
    let mut out = Vec::new();
    let config = crate::platform::xdg_config_home();
    let home = crate::platform::home_dir();

    if let Some(cfg) = config.as_ref() {
        let heroic = cfg.join("heroic");
        out.push(LegendarySource {
            origin: LegendaryOrigin::HeroicNative,
            config_dir: heroic.join("legendaryConfig").join("legendary"),
            heroic_dir: Some(heroic),
        });
    }
    if let Some(h) = home.as_ref() {
        let heroic = h.join(".var/app/com.heroicgameslauncher.hgl/config/heroic");
        out.push(LegendarySource {
            origin: LegendaryOrigin::HeroicFlatpak,
            config_dir: heroic.join("legendaryConfig").join("legendary"),
            heroic_dir: Some(heroic),
        });
    }
    let standalone = std::env::var_os("LEGENDARY_CONFIG_PATH")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| config.as_ref().map(|c| c.join("legendary")));
    if let Some(dir) = standalone {
        out.push(LegendarySource {
            origin: LegendaryOrigin::Legendary,
            config_dir: dir,
            heroic_dir: None,
        });
    }
    out.retain(|s| s.config_dir.join("installed.json").is_file());
    out
}

#[cfg(not(target_os = "linux"))]
pub fn legendary_sources() -> Vec<LegendarySource> {
    Vec::new()
}

pub fn parse_legendary_installed(raw: &str) -> Vec<LegendaryInstalled> {
    let Ok(map) = serde_json::from_str::<HashMap<String, LegendaryInstalled>>(raw) else {
        return Vec::new();
    };
    let mut games: Vec<LegendaryInstalled> = map
        .into_iter()
        .map(|(key, mut g)| {
            if g.app_name.trim().is_empty() {
                g.app_name = key;
            }
            g
        })
        .filter(|g| !g.is_dlc && !g.app_name.trim().is_empty() && !g.install_path.trim().is_empty())
        .collect();
    games.sort_by(|a, b| a.app_name.cmp(&b.app_name));
    games
}

/// Heroic playtime store: `{ "<appName>": { "lastPlayed": ISO, "totalPlayed": minutes } }`.
pub fn parse_heroic_timestamps(raw: &str) -> HashMap<String, (u64, u64)> {
    let mut out = HashMap::new();
    let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(raw) else {
        return out;
    };
    for (app, v) in map {
        let last = v
            .get("lastPlayed")
            .and_then(|x| x.as_str())
            .and_then(crate::platform::parse_iso8601_secs)
            .unwrap_or(0);
        let total = v
            .get("totalPlayed")
            .and_then(|x| x.as_f64())
            .map(|m| m.max(0.0) as u64)
            .unwrap_or(0);
        out.insert(app, (last, total));
    }
    out
}

/// Reads Legendary's per-game catalog metadata into the same catalog map the
/// Windows launcher cache produces (keyed by catalog item id and `app:<name>`).
fn load_legendary_catalog(config_dir: &Path) -> (HashMap<String, EpicCatalogEntry>, HashMap<String, (String, String)>) {
    let mut items = Vec::new();
    // app_name -> (namespace, catalog item id)
    let mut ids = HashMap::new();
    if let Ok(entries) = fs::read_dir(config_dir.join("metadata")) {
        for e in entries.flatten() {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) != Some("json") {
                continue;
            }
            let Ok(raw) = fs::read(&p) else { continue };
            let Ok(file) = serde_json::from_slice::<LegendaryMetadataFile>(&raw) else {
                continue;
            };
            let meta = file.metadata;
            let ns = meta.get("namespace").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let id = meta.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if !file.app_name.is_empty() && !id.is_empty() {
                ids.insert(file.app_name.clone(), (ns, id));
            }
            items.push(meta);
        }
    }
    let raw = serde_json::to_vec(&serde_json::Value::Array(items)).unwrap_or_default();
    (parse_epic_catalog_json(&raw), ids)
}

pub fn build_legendary_games(
    installed: &[LegendaryInstalled],
    catalog: &HashMap<String, EpicCatalogEntry>,
    ids: &HashMap<String, (String, String)>,
    playtime: &HashMap<String, (u64, u64)>,
    verify_disk: bool,
) -> Vec<Game> {
    let mut out = Vec::new();
    for g in installed {
        let app_name = g.app_name.trim().to_string();
        let install_dir = g.install_path.trim().to_string();
        if verify_disk && !Path::new(&install_dir).exists() {
            continue;
        }
        let (ns, item_id) = ids.get(&app_name).cloned().unwrap_or_default();
        if ns.eq_ignore_ascii_case("ue") {
            continue;
        }
        let cat = catalog
            .get(&item_id)
            .or_else(|| catalog.get(&format!("app:{app_name}")))
            .or_else(|| catalog.get(&format!("app:{}", app_name.to_ascii_lowercase())));
        let exe = g.executable.trim().trim_start_matches(['/', '\\']).replace('\\', "/");
        let exe_path = if exe.is_empty() {
            None
        } else {
            Some(Path::new(&install_dir).join(exe).to_string_lossy().to_string())
        };
        let (last_played, minutes) = playtime.get(&app_name).copied().unwrap_or((0, 0));
        let name = if g.title.trim().is_empty() {
            app_name.clone()
        } else {
            g.title.trim().to_string()
        };
        out.push(Game {
            id: format!("epic_{app_name}"),
            appid: Some(if item_id.is_empty() {
                format!("epic_{app_name}")
            } else {
                format!("{ns}:{item_id}:{app_name}")
            }),
            name,
            source: "epic".to_string(),
            size_on_disk: g.install_size,
            last_played,
            playtime_minutes: minutes,
            playtime_2weeks_minutes: 0,
            exe_path,
            install_dir: Some(install_dir),
            hero_url: cat.map(|c| c.hero_url.clone()).unwrap_or_default(),
            logo_url: cat.map(|c| c.logo_url.clone()).unwrap_or_default(),
            cover_url: cat.map(|c| c.cover_url.clone()).unwrap_or_default(),
            icon_url: cat.map(|c| c.icon_url.clone()).unwrap_or_default(),
            is_favorite: false,
            tag: "Epic".to_string(),
        });
    }
    out
}

fn read_heroic_playtime(src: &LegendarySource) -> HashMap<String, (u64, u64)> {
    src.heroic_dir
        .as_ref()
        .and_then(|d| fs::read_to_string(d.join("store").join("timestamp.json")).ok())
        .map(|raw| parse_heroic_timestamps(&raw))
        .unwrap_or_default()
}

/// Epic games installed through Heroic / Legendary (Linux only).
pub fn scan_legendary_games() -> Vec<Game> {
    let mut out: Vec<Game> = Vec::new();
    let mut seen = HashSet::new();
    for src in legendary_sources() {
        let Ok(raw) = fs::read_to_string(src.config_dir.join("installed.json")) else {
            continue;
        };
        let installed = parse_legendary_installed(&raw);
        let (catalog, ids) = load_legendary_catalog(&src.config_dir);
        let playtime = read_heroic_playtime(&src);
        for g in build_legendary_games(&installed, &catalog, &ids, &playtime, true) {
            if seen.insert(g.id.clone()) {
                out.push(g);
            }
        }
    }
    out
}

/// Which Legendary-based launcher installed this game, if any.
pub fn find_legendary_install(game_id: &str) -> Option<(LegendarySource, LegendaryInstalled)> {
    let app = game_id.strip_prefix("epic_").unwrap_or(game_id);
    for src in legendary_sources() {
        let Ok(raw) = fs::read_to_string(src.config_dir.join("installed.json")) else {
            continue;
        };
        if let Some(g) = parse_legendary_installed(&raw)
            .into_iter()
            .find(|g| g.app_name == app)
        {
            return Some((src, g));
        }
    }
    None
}

/// Launches an Epic game on Linux through the launcher that installed it.
/// Returns None when the game is not managed by Heroic / Legendary.
pub fn launch_legendary_game(game_id: &str, extra_args: Option<&str>) -> Option<Result<(), String>> {
    let (src, game) = find_legendary_install(game_id)?;
    let app = game.app_name.clone();
    let result = match src.origin {
        LegendaryOrigin::HeroicNative | LegendaryOrigin::HeroicFlatpak => {
            // Heroic registers the heroic:// scheme for both native and Flatpak installs.
            let uri = format!("heroic://launch?appName={app}&runner=legendary");
            crate::platform::open_uri(&uri)
                .map_err(|e| format!("Heroic launch failed ({uri}): {e}"))
        }
        LegendaryOrigin::Legendary => {
            let mut cmd = std::process::Command::new("legendary");
            cmd.args(["launch", &app]);
            if let Some(extra) = extra_args {
                cmd.args(extra.split_whitespace());
            }
            cmd.spawn()
                .map(|_| ())
                .map_err(|e| format!("legendary launch {app} failed: {e}"))
        }
    };
    Some(result)
}

/// Store details for a Heroic / Legendary game.
pub fn get_legendary_game_details(appid: &str) -> Option<GameDetails> {
    for src in legendary_sources() {
        let (catalog, _) = load_legendary_catalog(&src.config_dir);
        if let Some(d) = build_epic_game_details(appid, &catalog) {
            return Some(d);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_legendary_installed_and_build_games() {
        let raw = r#"{
            "Fortnite": {"app_name": "Fortnite", "title": "Fortnite", "install_path": "/games/Fortnite",
                "executable": "FortniteGame/Binaries/Win64/FortniteClient-Win64-Shipping.exe",
                "install_size": 100, "is_dlc": false, "platform": "Windows"},
            "SomeDlc": {"app_name": "SomeDlc", "title": "DLC", "install_path": "/games/Dlc", "is_dlc": true}
        }"#;
        let installed = parse_legendary_installed(raw);
        assert_eq!(installed.len(), 1);
        let mut ids = HashMap::new();
        ids.insert("Fortnite".to_string(), ("fn".to_string(), "4fe75bbc".to_string()));
        let mut playtime = HashMap::new();
        playtime.insert("Fortnite".to_string(), (1_700_000_000u64, 90u64));
        let games = build_legendary_games(&installed, &HashMap::new(), &ids, &playtime, false);
        assert_eq!(games.len(), 1);
        let g = &games[0];
        assert_eq!(g.id, "epic_Fortnite");
        assert_eq!(g.appid.as_deref(), Some("fn:4fe75bbc:Fortnite"));
        assert_eq!(g.playtime_minutes, 90);
        assert_eq!(g.last_played, 1_700_000_000);
        // Compared as paths: PathBuf::join uses `\` on Windows.
        assert_eq!(
            g.exe_path.as_deref().map(Path::new),
            Some(Path::new("/games/Fortnite/FortniteGame/Binaries/Win64/FortniteClient-Win64-Shipping.exe"))
        );
    }

    #[test]
    fn test_parse_heroic_timestamps() {
        let raw = r#"{"Fortnite": {"firstPlayed": "2024-01-01T00:00:00.000Z", "lastPlayed": "2024-03-01T12:00:00.000Z", "totalPlayed": 125}}"#;
        let map = parse_heroic_timestamps(raw);
        assert_eq!(map.get("Fortnite"), Some(&(1_709_294_400, 125)));
    }

    #[test]
    fn test_decode_base64() {
        let b64 = "eyJoZWxsbyI6\r\nIndvcmxkIn0=";
        let decoded = decode_base64(b64).expect("base64 decode");
        assert_eq!(String::from_utf8(decoded).unwrap(), r#"{"hello":"world"}"#);
    }

    #[test]
    fn test_parse_epic_manifests_filters_engines_plugins_and_aggregates_dlc() {
        let manifests = vec![
            EpicManifest {
                display_name: "Fortnite".into(),
                app_name: "Fortnite".into(),
                catalog_namespace: "fn".into(),
                catalog_item_id: "4fe75bbc".into(),
                install_location: "D:/Jeux/Fortnite".into(),
                launch_executable: "FortniteGame/Binaries/Win64/FortniteBootstrapper.exe".into(),
                install_size: 70_000,
                b_is_incomplete_install: false,
                main_game_app_name: String::new(),
                app_categories: vec!["games".into(), "applications".into()],
                ..Default::default()
            },
            EpicManifest {
                display_name: "Contenu de LEGO Fortnite".into(),
                app_name: "lego_dlc".into(),
                catalog_namespace: "fn".into(),
                catalog_item_id: "b619".into(),
                install_location: "D:/Jeux/Fortnite".into(),
                launch_executable: String::new(),
                install_size: 8_000,
                b_is_incomplete_install: false,
                main_game_app_name: "Fortnite".into(),
                app_categories: vec!["hidden".into()],
                ..Default::default()
            },
            EpicManifest {
                display_name: "Unreal Engine".into(),
                app_name: "UE_5.8".into(),
                catalog_namespace: "ue".into(),
                catalog_item_id: "18b3".into(),
                install_location: "D:/UE_5.8".into(),
                launch_executable: "Engine/Binaries/Win64/UnrealEditor.exe".into(),
                install_size: 30_000_000,
                b_is_incomplete_install: false,
                main_game_app_name: String::new(),
                app_categories: vec!["engines/ue5".into(), "engines".into()],
                ..Default::default()
            },
            EpicManifest {
                display_name: "Quixel Bridge".into(),
                app_name: "QuixelBridge_5.8".into(),
                catalog_namespace: "ue".into(),
                catalog_item_id: "1ce5".into(),
                install_location: "D:/UE_5.8".into(),
                launch_executable: String::new(),
                install_size: 250_000,
                b_is_incomplete_install: false,
                main_game_app_name: "UE_5.8".into(),
                app_categories: vec!["plugins/engine".into(), "plugins".into()],
                ..Default::default()
            },
            EpicManifest {
                display_name: "Incomplete Game".into(),
                app_name: "Incomplete".into(),
                catalog_namespace: "ns".into(),
                catalog_item_id: "inc".into(),
                install_location: "D:/Games/Inc".into(),
                launch_executable: "game.exe".into(),
                install_size: 5_000,
                b_is_incomplete_install: true,
                main_game_app_name: String::new(),
                app_categories: vec!["games".into()],
                ..Default::default()
            },
        ];

        let catalog = HashMap::new();
        let games = parse_epic_manifests(&manifests, &catalog, false);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].id, "epic_Fortnite");
        assert_eq!(games[0].source, "epic");
        assert_eq!(games[0].size_on_disk, 78_000);
        assert_eq!(
            games[0].appid.as_deref(),
            Some("fn:4fe75bbc:Fortnite")
        );
    }

    #[test]
    fn test_parse_epic_catalog_and_details() {
        let json = br#"[{
            "id": "4fe75bbc",
            "title": "Fortnite",
            "description": "Battle Royale & Zero Build",
            "developer": "Epic Games",
            "keyImages": [
                {"type": "DieselGameBox", "url": "https://cdn.epic.test/wide.jpg"},
                {"type": "DieselGameBoxTall", "url": "https://cdn.epic.test/tall.jpg"},
                {"type": "AndroidIcon", "url": "https://cdn.epic.test/icon.png"}
            ],
            "releaseInfo": [
                {"appId": "Fortnite", "dateAdded": "2014-09-11T00:00:00.000Z"}
            ]
        }]"#;

        let catalog = parse_epic_catalog_json(json);
        let entry = catalog.get("4fe75bbc").expect("catalog entry");
        assert_eq!(entry.hero_url, "https://cdn.epic.test/wide.jpg");
        assert_eq!(entry.cover_url, "https://cdn.epic.test/tall.jpg");
        assert_eq!(entry.icon_url, "https://cdn.epic.test/icon.png");

        let details =
            build_epic_game_details("fn:4fe75bbc:Fortnite", &catalog).expect("details");
        assert_eq!(details.short_description, "Battle Royale & Zero Build");
        assert_eq!(details.developers, vec!["Epic Games"]);
        assert_eq!(details.release_date, "2014-09-11");
        assert_eq!(details.screenshots, vec!["https://cdn.epic.test/wide.jpg"]);
    }

    #[cfg(any(target_os = "windows", target_os = "macos"))]
    #[test]
    fn test_launcher_installed_fallback_record_deserializes() {
        let raw = br#"{
            "InstallationList": [{
                "InstallLocation": "/Games/Example",
                "NamespaceId": "example-namespace",
                "ItemId": "example-item",
                "ArtifactId": "ExampleGame",
                "AppName": "example_game"
            }]
        }"#;
        let parsed: LauncherInstalledFile =
            serde_json::from_slice(raw).expect("LauncherInstalled.dat record");
        let entry = parsed.installation_list.first().expect("installation");
        assert_eq!(entry.install_location, "/Games/Example");
        assert_eq!(entry.app_name, "example_game");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn test_native_epic_install_log_uses_latest_record_per_installation() {
        let raw = concat!(
            "{\"installationId\":\"install-1\",\"version\":\"1\"}\n",
            "not-json\n",
            "{\"installationId\":\"install-2\",\"version\":\"1\"}\n",
            "{\"installationId\":\"install-1\",\"version\":\"2\"}\n"
        );
        let records = latest_native_install_records(raw);
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].0, "install-1");
        assert_eq!(records[0].1["version"], "2");
        assert_eq!(records[1].0, "install-2");
    }

    #[test]
    fn test_epic_launch_uri() {
        assert_eq!(
            epic_launch_uri("fn:4fe75bbc:Fortnite"),
            "com.epicgames.launcher://apps/fn%3A4fe75bbc%3AFortnite?action=launch&silent=true"
        );
    }

    #[test]
    fn test_split_launch_args_and_direct_launch_policy() {
        let args = split_launch_args("--launch-product=valorant --token \"abc def\" -silent");
        assert_eq!(
            args,
            vec!["--launch-product=valorant", "--token", "abc def", "-silent"]
        );
        assert!(requires_epic_launcher_auth("Fortnite", "fn", "Fortnite"));
        assert!(requires_epic_launcher_auth("Sugar", "9773aa1aa", "Rocket League"));
        assert!(!requires_epic_launcher_auth(
            "602eb4abc8",
            "cbd5b3d3",
            "VALORANT"
        ));
    }
}
