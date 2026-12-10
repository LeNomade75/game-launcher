use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

use crate::models::AppSettings;

/// In-memory copy of launcher_data.json. Every command and the background
/// watcher read settings constantly; only saves touch the disk.
static CACHE: Mutex<Option<AppSettings>> = Mutex::new(None);

fn settings_file_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("Impossible d'accéder au dossier config: {e}"))?;
    Ok(dir.join("launcher_data.json"))
}

fn read_from_disk(app: &AppHandle) -> AppSettings {
    let Ok(path) = settings_file_path(app) else {
        return AppSettings::default();
    };
    let Ok(raw) = fs::read_to_string(&path) else {
        return AppSettings::default();
    };
    match serde_json::from_str(&raw) {
        Ok(settings) => settings,
        Err(_) => {
            // Keep the unreadable file aside so the next save can't silently
            // wipe the user's playtime history and favorites.
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let _ = fs::copy(&path, path.with_file_name(format!("launcher_data.corrupt-{stamp}.json")));
            AppSettings::default()
        }
    }
}

pub fn load_settings(app: &AppHandle) -> AppSettings {
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    cache.get_or_insert_with(|| read_from_disk(app)).clone()
}

pub fn save_settings_to_disk(app: &AppHandle, settings: &AppSettings) -> Result<(), String> {
    let path = settings_file_path(app)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Impossible de créer le dossier config: {e}"))?;
    }
    let json = serde_json::to_string_pretty(settings)
        .map_err(|e| format!("Erreur sérialisation JSON: {e}"))?;

    // Held across the write so concurrent saves land in order and the cache
    // always matches the file.
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    // Write-then-rename: a crash mid-save leaves the previous file intact.
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json).map_err(|e| format!("Erreur écriture config: {e}"))?;
    fs::rename(&tmp, &path).map_err(|e| format!("Erreur écriture config: {e}"))?;
    *cache = Some(settings.clone());
    Ok(())
}
