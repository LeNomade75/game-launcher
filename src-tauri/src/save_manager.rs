use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::{AppHandle, Manager};

#[derive(Debug, Clone, Serialize)]
pub struct SaveManagerStatus {
    pub ludusavi_path: Option<String>,
    pub ludusavi_version: Option<String>,
    pub rclone_path: Option<String>,
    pub rclone_version: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SaveManagerCommandResult {
    pub success: bool,
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct SaveManagerConfig {
    ludusavi_path: Option<String>,
}

fn config_file(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_config_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("save-manager.json"))
}

fn load_config(app: &AppHandle) -> SaveManagerConfig {
    config_file(app)
        .ok()
        .and_then(|path| fs::read_to_string(path).ok())
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn find_on_path(names: &[&str]) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    for directory in std::env::split_paths(&paths) {
        for name in names {
            let candidate = directory.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn resolve_ludusavi(app: &AppHandle) -> Option<PathBuf> {
    let config = load_config(app);
    if let Some(path) = config.ludusavi_path {
        let candidate = PathBuf::from(path);
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    if let Ok(data_dir) = app.path().app_local_data_dir() {
        let bundled = data_dir.join("tools").join("ludusavi");
        #[cfg(target_os = "windows")]
        let candidates = [bundled.join("ludusavi.exe"), bundled.join("ludusavi")];
        #[cfg(not(target_os = "windows"))]
        let candidates = [bundled.join("ludusavi"), bundled.join("ludusavi.exe")];
        if let Some(path) = candidates.iter().find(|path| path.is_file()) {
            return Some(path.clone());
        }
    }

    #[cfg(target_os = "windows")]
    let names = ["ludusavi.exe", "ludusavi"];
    #[cfg(not(target_os = "windows"))]
    let names = ["ludusavi", "ludusavi.exe"];
    find_on_path(&names)
}

fn resolve_rclone() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let names = ["rclone.exe", "rclone"];
    #[cfg(not(target_os = "windows"))]
    let names = ["rclone", "rclone.exe"];
    find_on_path(&names)
}

fn version(path: &Path) -> Option<String> {
    let output = Command::new(path).arg("--version").output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    text.lines().next().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

#[tauri::command]
pub fn save_manager_status(app: AppHandle) -> SaveManagerStatus {
    let ludusavi = resolve_ludusavi(&app);
    let rclone = resolve_rclone();
    SaveManagerStatus {
        ludusavi_path: ludusavi.as_ref().map(|p| p.to_string_lossy().to_string()),
        ludusavi_version: ludusavi.as_deref().and_then(version),
        rclone_path: rclone.as_ref().map(|p| p.to_string_lossy().to_string()),
        rclone_version: rclone.as_deref().and_then(version),
    }
}

#[tauri::command]
pub fn save_manager_set_ludusavi_path(app: AppHandle, path: String) -> Result<SaveManagerStatus, String> {
    let candidate = PathBuf::from(path.trim());
    if !candidate.is_file() {
        return Err("Le fichier Ludusavi sélectionné n'existe pas.".to_string());
    }
    let output = Command::new(&candidate).arg("--version").output()
        .map_err(|e| format!("Impossible d'exécuter Ludusavi : {e}"))?;
    if !output.status.success() {
        return Err("Le fichier sélectionné ne semble pas être l'exécutable Ludusavi.".to_string());
    }
    let config = SaveManagerConfig {
        ludusavi_path: Some(candidate.to_string_lossy().to_string()),
    };
    let path = config_file(&app)?;
    fs::write(path, serde_json::to_vec_pretty(&config).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    Ok(save_manager_status(app))
}


#[tauri::command]
pub fn save_manager_launch_gui(app: AppHandle) -> Result<(), String> {
    let executable = resolve_ludusavi(&app)
        .ok_or_else(|| "Ludusavi est introuvable. Sélectionnez son exécutable dans Game Launcher.".to_string())?;
    Command::new(executable)
        .arg("gui")
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Impossible de démarrer l'interface officielle de Ludusavi : {e}"))
}

#[tauri::command]
pub fn save_manager_run(app: AppHandle, action: String, game_name: Option<String>) -> Result<SaveManagerCommandResult, String> {
    let executable = resolve_ludusavi(&app)
        .ok_or_else(|| "Ludusavi est introuvable. Sélectionnez son exécutable dans Game Launcher.".to_string())?;

    let mut args: Vec<String> = match action.as_str() {
        "preview-backup" => vec!["backup".into(), "--preview".into(), "--api".into()],
        "backup" => vec!["backup".into(), "--api".into(), "--force".into()],
        "preview-restore" => vec!["restore".into(), "--preview".into(), "--api".into()],
        "restore" => vec!["restore".into(), "--api".into(), "--gui".into()],
        "backups" => vec!["backups".into(), "--api".into()],
        "cloud-upload" => vec!["cloud".into(), "upload".into(), "--api".into()],
        "cloud-download" => vec!["cloud".into(), "download".into(), "--api".into()],
        "manifest-update" => vec!["manifest".into(), "update".into()],
        _ => return Err("Action Ludusavi non autorisée.".to_string()),
    };

    if matches!(action.as_str(), "preview-backup" | "backup" | "preview-restore" | "restore") {
        if let Some(name) = game_name.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
            args.push(name);
        }
    }

    let output = Command::new(executable)
        .args(&args)
        .output()
        .map_err(|e| format!("Échec du lancement de Ludusavi : {e}"))?;

    Ok(SaveManagerCommandResult {
        success: output.status.success(),
        exit_code: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).to_string(),
        stderr: String::from_utf8_lossy(&output.stderr).to_string(),
    })
}
