use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

use crate::models::AppSettings;

fn settings_file_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("Impossible d'accéder au dossier config: {e}"))?;
    Ok(dir.join("launcher_data.json"))
}

pub fn load_settings(app: &AppHandle) -> AppSettings {
    let Ok(path) = settings_file_path(app) else {
        return AppSettings::default();
    };
    let Ok(raw) = fs::read_to_string(path) else {
        return AppSettings::default();
    };
    let mut settings: AppSettings = serde_json::from_str(&raw).unwrap_or_default();

    // Prism was previously always part of the built-in launcher scan. Surface it as
    // an optional plugin without silently turning it off for existing installations.
    if !settings.plugins_initialized {
        if !settings.enabled_plugins.iter().any(|id| id == "minecraft_prism") {
            settings.enabled_plugins.push("minecraft_prism".to_string());
        }
        settings.plugins_initialized = true;
        let _ = save_settings_to_disk(app, &settings);
    }

    settings
}

pub fn save_settings_to_disk(app: &AppHandle, settings: &AppSettings) -> Result<(), String> {
    let path = settings_file_path(app)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Impossible de créer le dossier config: {e}"))?;
    }
    let json = serde_json::to_string_pretty(settings)
        .map_err(|e| format!("Erreur sérialisation JSON: {e}"))?;
    // Keep up to five local recovery snapshots, at most one every six hours.
    if path.exists() {
        let first_backup = path.with_extension("json.bak.1");
        let should_snapshot = fs::metadata(&first_backup)
            .and_then(|meta| meta.modified())
            .ok()
            .and_then(|modified| modified.elapsed().ok())
            .map(|age| age.as_secs() >= 6 * 60 * 60)
            .unwrap_or(true);
        if should_snapshot {
            for index in (1..=4).rev() {
                let from = path.with_extension(format!("json.bak.{index}"));
                let to = path.with_extension(format!("json.bak.{}", index + 1));
                if from.exists() {
                    let _ = fs::copy(from, to);
                }
            }
            let backup = path.with_extension("json.bak.1");
            fs::copy(&path, &backup)
                .map_err(|e| format!("Impossible de sauvegarder la config: {e}"))?;
        }
    }

    fs::write(&path, json).map_err(|e| format!("Erreur écriture config: {e}"))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600))
            .map_err(|e| format!("Impossible de protéger le fichier config: {e}"))?;
    }

    Ok(())
}
