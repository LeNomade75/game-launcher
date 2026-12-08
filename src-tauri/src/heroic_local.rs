//! Linux Epic/GOG support through Heroic Games Launcher (legendary + gogdl) config files.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::models::Game;

fn config_roots() -> Vec<PathBuf> {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return Vec::new();
    };
    let xdg = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".config"));
    vec![
        xdg.join("heroic"),
        home.join(".var/app/com.heroicgameslauncher.hgl/config/heroic"),
    ]
}

fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

fn dir_size(dir: &Path, depth: u8) -> u64 {
    if depth > 4 {
        return 0;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .map(|e| match e.metadata() {
            Ok(m) if m.is_dir() => dir_size(&e.path(), depth + 1),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

#[derive(Default, Clone)]
struct LibEntry {
    title: String,
    cover: String,
    square: String,
}

fn build_game(
    prefix: &str,
    source: &str,
    tag: &str,
    app_name: &str,
    lib: &LibEntry,
    fallback_title: &str,
    install: &str,
    exe: Option<String>,
) -> Option<Game> {
    let title = if lib.title.is_empty() { fallback_title } else { lib.title.as_str() };
    if install.is_empty() || !Path::new(install).exists() {
        return None;
    }
    Some(Game {
        id: format!("{prefix}_{app_name}"),
        appid: Some(app_name.to_string()),
        name: if title.is_empty() { app_name.to_string() } else { title.to_string() },
        source: source.to_string(),
        size_on_disk: dir_size(Path::new(install), 0),
        last_played: 0,
        playtime_minutes: 0,
        playtime_2weeks_minutes: 0,
        exe_path: exe,
        install_dir: Some(install.to_string()),
        hero_url: lib.cover.clone(),
        logo_url: String::new(),
        cover_url: if lib.cover.is_empty() { lib.square.clone() } else { lib.cover.clone() },
        icon_url: if lib.square.is_empty() { lib.cover.clone() } else { lib.square.clone() },
        is_favorite: false,
        tag: tag.to_string(),
    })
}

/// Title and artwork URLs from Heroic's cached store metadata, keyed by app name.
fn library_entries(path: &Path) -> HashMap<String, LibEntry> {
    let mut out = HashMap::new();
    if let Some(v) = read_json(path) {
        if let Some(arr) = v.get("library").or_else(|| v.get("games")).and_then(|x| x.as_array()) {
            for g in arr {
                let text = |k: &str| g.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
                let app = text("app_name");
                if app.is_empty() {
                    continue;
                }
                out.insert(
                    app,
                    LibEntry {
                        title: text("title"),
                        cover: text("art_cover"),
                        square: text("art_square"),
                    },
                );
            }
        }
    }
    out
}

pub fn scan_heroic_epic_games() -> Vec<Game> {
    let mut out: Vec<Game> = Vec::new();
    for root in config_roots() {
        let lib = library_entries(&root.join("store_cache/legendary_library.json"));
        let paths = [
            root.join("legendaryConfig/legendary/installed.json"),
            home_legendary(),
        ];
        for p in paths {
            let Some(Value::Object(map)) = read_json(&p) else {
                continue;
            };
            for (app_name, g) in map {
                if g.get("is_dlc").and_then(|x| x.as_bool()).unwrap_or(false) {
                    continue;
                }
                let install = g.get("install_path").and_then(|x| x.as_str()).unwrap_or("");
                let entry = lib.get(&app_name).cloned().unwrap_or_default();
                let own_title = g.get("title").and_then(|x| x.as_str()).unwrap_or("");
                let exe = g
                    .get("executable")
                    .and_then(|x| x.as_str())
                    .map(|e| Path::new(install).join(e).to_string_lossy().to_string())
                    .filter(|p| Path::new(p).exists());
                if out.iter().any(|x| x.appid.as_deref() == Some(app_name.as_str())) {
                    continue;
                }
                if let Some(game) = build_game("epic", "epic", "Epic", &app_name, &entry, own_title, install, exe) {
                    out.push(game);
                }
            }
        }
    }
    out
}

fn home_legendary() -> PathBuf {
    std::env::var_os("HOME")
        .map(|h| PathBuf::from(h).join(".config/legendary/installed.json"))
        .unwrap_or_default()
}

pub fn scan_heroic_gog_games() -> Vec<Game> {
    let mut out: Vec<Game> = Vec::new();
    for root in config_roots() {
        let lib = library_entries(&root.join("store_cache/gog_library.json"));
        let Some(v) = read_json(&root.join("gog_store/installed.json")) else {
            continue;
        };
        let Some(arr) = v.get("installed").and_then(|x| x.as_array()) else {
            continue;
        };
        for g in arr {
            let Some(app_name) = g.get("appName").and_then(|x| x.as_str()) else {
                continue;
            };
            let install = g.get("install_path").and_then(|x| x.as_str()).unwrap_or("");
            let entry = lib.get(app_name).cloned().unwrap_or_default();
            if out.iter().any(|x| x.appid.as_deref() == Some(app_name)) {
                continue;
            }
            if let Some(game) = build_game("gog", "gog", "GOG", app_name, &entry, "", install, None) {
                out.push(game);
            }
        }
    }
    out
}

pub fn heroic_launch_uri(runner: &str, app_name: &str) -> String {
    format!("heroic://launch/{runner}/{app_name}")
}
