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


#[derive(Debug, Deserialize)]
struct LudusaviRelease { assets: Vec<LudusaviReleaseAsset> }
#[derive(Debug, Deserialize)]
struct LudusaviReleaseAsset { name: String, browser_download_url: String }

fn ludusavi_asset_matches(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    #[cfg(target_os = "windows")]
    { lower.ends_with("-win64.zip") }
    #[cfg(target_os = "macos")]
    { lower.ends_with("-mac.tar.gz") }
    #[cfg(target_os = "linux")]
    { lower.ends_with("-linux.tar.gz") }
}

fn extract_tar_gz(bytes: &[u8], target: &Path) -> Result<(), String> {
    let archive_path = std::env::temp_dir().join(format!(
        "game-launcher-ludusavi-{}.tar.gz",
        std::process::id()
    ));
    fs::write(&archive_path, bytes).map_err(|e| e.to_string())?;
    let status = Command::new("tar")
        .arg("-xzf")
        .arg(&archive_path)
        .arg("-C")
        .arg(target)
        .status()
        .map_err(|e| format!("Impossible d'extraire l'archive Ludusavi (tar requis) : {e}"))?;
    let _ = fs::remove_file(&archive_path);
    if !status.success() {
        return Err("Extraction de l'archive Ludusavi échouée.".to_string());
    }
    Ok(())
}

fn find_executable(root: &Path, names: &[&str]) -> Option<PathBuf> {
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let entries = fs::read_dir(&directory).ok()?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.file_name().and_then(|v| v.to_str())
                .map(|name| names.iter().any(|candidate| name.eq_ignore_ascii_case(candidate)))
                .unwrap_or(false)
            {
                return Some(path);
            }
        }
    }
    None
}

fn extract_zip(bytes: &[u8], target: &Path) -> Result<(), String> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes))
        .map_err(|e| format!("Archive Ludusavi invalide : {e}"))?;
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).map_err(|e| e.to_string())?;
        let relative = match file.enclosed_name() { Some(path) => path.to_path_buf(), None => continue };
        let output = target.join(relative);
        if file.is_dir() {
            fs::create_dir_all(&output).map_err(|e| e.to_string())?;
        } else {
            if let Some(parent) = output.parent() { fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
            let mut out = fs::File::create(&output).map_err(|e| e.to_string())?;
            std::io::copy(&mut file, &mut out).map_err(|e| e.to_string())?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&output, fs::Permissions::from_mode(0o755));
            }
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn save_manager_install_ludusavi(app: AppHandle) -> Result<SaveManagerStatus, String> {
    if let Some(current) = resolve_ludusavi(&app) {
        if version(&current).is_some() {
            let manifest = Command::new(&current).args(["manifest", "update"]).output()
                .map_err(|e| format!("Mise à jour du manifeste Ludusavi impossible : {e}"))?;
            if !manifest.status.success() {
                return Err(format!("Ludusavi est détecté, mais la mise à jour du manifeste a échoué : {}", String::from_utf8_lossy(&manifest.stderr)));
            }
            return Ok(save_manager_status(app));
        }
    }
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(180))
        .user_agent(concat!("GameLauncher/", env!("CARGO_PKG_VERSION")))
        .redirect(reqwest::redirect::Policy::limited(5))
        .build().map_err(|e| e.to_string())?;
    let release: LudusaviRelease = client.get("https://api.github.com/repos/mtkennerly/ludusavi/releases/latest")
        .send().await.map_err(|e| format!("Lecture des releases Ludusavi impossible : {e}"))?
        .error_for_status().map_err(|e| e.to_string())?
        .json().await.map_err(|e| format!("Réponse des releases Ludusavi invalide : {e}"))?;
    let asset = release.assets.iter().find(|asset| ludusavi_asset_matches(&asset.name))
        .ok_or_else(|| "Aucun paquet Ludusavi compatible avec cette plateforme n'a été publié.".to_string())?;
    let bytes = client.get(&asset.browser_download_url).send().await
        .map_err(|e| format!("Téléchargement de Ludusavi impossible : {e}"))?
        .error_for_status().map_err(|e| e.to_string())?
        .bytes().await.map_err(|e| e.to_string())?;
    if bytes.is_empty() || bytes.len() > 350 * 1024 * 1024 {
        return Err("Archive Ludusavi vide ou trop volumineuse.".to_string());
    }
    let data_dir = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    let install_dir = data_dir.join("tools").join("ludusavi");
    fs::create_dir_all(&install_dir).map_err(|e| e.to_string())?;
    if asset.name.to_ascii_lowercase().ends_with(".zip") {
        extract_zip(&bytes, &install_dir)?;
    } else if asset.name.to_ascii_lowercase().ends_with(".tar.gz") {
        extract_tar_gz(&bytes, &install_dir)?;
    } else {
        return Err("Format d'archive Ludusavi non pris en charge.".to_string());
    }
    #[cfg(target_os = "windows")]
    let executable = find_executable(&install_dir, &["ludusavi.exe"])
        .ok_or_else(|| "ludusavi.exe introuvable dans l'archive Windows.".to_string())?;
    #[cfg(not(target_os = "windows"))]
    let executable = find_executable(&install_dir, &["ludusavi"])
        .ok_or_else(|| "Exécutable Ludusavi introuvable dans l'archive.".to_string())?;
    if !executable.is_file() {
        return Err("L'exécutable attendu n'a pas été trouvé dans l'archive Ludusavi.".to_string());
    }
    let check = Command::new(&executable).arg("--version").output()
        .map_err(|e| format!("Ludusavi téléchargé ne peut pas être exécuté : {e}"))?;
    if !check.status.success() { return Err("La vérification de l'exécutable Ludusavi a échoué.".to_string()); }
    let config = SaveManagerConfig { ludusavi_path: Some(executable.to_string_lossy().to_string()) };
    fs::write(config_file(&app)?, serde_json::to_vec_pretty(&config).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let manifest = Command::new(&executable).args(["manifest", "update"]).output()
        .map_err(|e| format!("Initialisation du manifeste Ludusavi impossible : {e}"))?;
    if !manifest.status.success() {
        return Err(format!("Ludusavi est installé, mais l'initialisation du manifeste a échoué : {}", String::from_utf8_lossy(&manifest.stderr)));
    }
    Ok(save_manager_status(app))
}

#[tauri::command]
pub async fn download_playnite_exporter() -> Result<String, String> {
    let version = env!("CARGO_PKG_VERSION");
    let url = format!("https://github.com/LeNomade75/game-launcher/releases/download/v{version}/GameLauncherCustomGamesExporter.pext");
    let client = reqwest::Client::builder().timeout(std::time::Duration::from_secs(60))
        .user_agent(concat!("GameLauncher/", env!("CARGO_PKG_VERSION")))
        .redirect(reqwest::redirect::Policy::limited(5)).build().map_err(|e| e.to_string())?;
    let response = client.get(&url).send().await.map_err(|e| e.to_string())?;
    if !response.status().is_success() {
        return Err(format!("Plugin Playnite indisponible pour la release v{version} (HTTP {}). Vérifiez que le fichier .pext est publié dans cette release.", response.status()));
    }
    let bytes = response.bytes().await.map_err(|e| e.to_string())?;
    if bytes.is_empty() || bytes.len() > 30 * 1024 * 1024 {
        return Err("Fichier du plugin Playnite vide ou trop volumineux.".to_string());
    }
    let dir = std::env::temp_dir().join("game-launcher-playnite");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let target = dir.join("GameLauncherCustomGamesExporter.pext");
    fs::write(&target, bytes).map_err(|e| e.to_string())?;
    Ok(target.to_string_lossy().to_string())
}


#[derive(Debug, Deserialize)]
struct LudusaviRelease {
    assets: Vec<LudusaviReleaseAsset>,
}

#[derive(Debug, Deserialize)]
struct LudusaviReleaseAsset {
    name: String,
    browser_download_url: String,
}

fn ludusavi_asset_matches(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    #[cfg(target_os = "windows")]
    { lower.ends_with(".zip") && (lower.contains("windows") || lower.contains("win")) }
    #[cfg(target_os = "macos")]
    { lower.ends_with(".zip") || lower.ends_with(".tar.gz") }
    #[cfg(target_os = "linux")]
    { lower.ends_with(".appimage") || lower.ends_with(".tar.gz") || lower.ends_with(".zip") }
}

fn extract_zip(bytes: &[u8], target: &Path) -> Result<(), String> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes))
        .map_err(|e| format!("Archive Ludusavi invalide : {e}"))?;
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).map_err(|e| e.to_string())?;
        let relative = match file.enclosed_name() {
            Some(path) => path.to_path_buf(),
            None => continue,
        };
        let output = target.join(relative);
        if file.is_dir() {
            fs::create_dir_all(&output).map_err(|e| e.to_string())?;
        } else {
            if let Some(parent) = output.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut out = fs::File::create(&output).map_err(|e| e.to_string())?;
            std::io::copy(&mut file, &mut out).map_err(|e| e.to_string())?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&output, fs::Permissions::from_mode(0o755));
            }
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn save_manager_install_ludusavi(app: AppHandle) -> Result<SaveManagerStatus, String> {
    if let Some(current) = resolve_ludusavi(&app) {
        if version(&current).is_some() {
            return Ok(save_manager_status(app));
        }
    }

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(180))
        .user_agent(concat!("GameLauncher/", env!("CARGO_PKG_VERSION")))
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()
        .map_err(|e| e.to_string())?;

    let release: LudusaviRelease = client
        .get("https://api.github.com/repos/mtkennerly/ludusavi/releases/latest")
        .send()
        .await
        .map_err(|e| format!("Lecture des releases Ludusavi impossible : {e}"))?
        .error_for_status()
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| format!("Réponse des releases Ludusavi invalide : {e}"))?;

    let asset = release.assets.iter()
        .find(|asset| ludusavi_asset_matches(&asset.name))
        .ok_or_else(|| "Aucun paquet Ludusavi compatible avec cette plateforme n'a été publié.".to_string())?;

    let bytes = client
        .get(&asset.browser_download_url)
        .send()
        .await
        .map_err(|e| format!("Téléchargement de Ludusavi impossible : {e}"))?
        .error_for_status()
        .map_err(|e| e.to_string())?
        .bytes()
        .await
        .map_err(|e| e.to_string())?;

    if bytes.is_empty() || bytes.len() > 350 * 1024 * 1024 {
        return Err("Archive Ludusavi vide ou trop volumineuse.".to_string());
    }

    let data_dir = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    let install_dir = data_dir.join("tools").join("ludusavi");
    fs::create_dir_all(&install_dir).map_err(|e| e.to_string())?;

    if asset.name.to_ascii_lowercase().ends_with(".zip") {
        extract_zip(&bytes, &install_dir)?;
    } else {
        return Err("Le format de l'archive publiée n'est pas encore pris en charge automatiquement.".to_string());
    }

    #[cfg(target_os = "windows")]
    let executable = install_dir.join("ludusavi.exe");
    #[cfg(not(target_os = "windows"))]
    let executable = install_dir.join("ludusavi");

    if !executable.is_file() {
        return Err("L'exécutable attendu n'a pas été trouvé dans l'archive Ludusavi.".to_string());
    }

    let check = Command::new(&executable)
        .arg("--version")
        .output()
        .map_err(|e| format!("Ludusavi téléchargé ne peut pas être exécuté : {e}"))?;
    if !check.status.success() {
        return Err("La vérification de l'exécutable Ludusavi a échoué.".to_string());
    }

    let config = SaveManagerConfig {
        ludusavi_path: Some(executable.to_string_lossy().to_string()),
    };
    fs::write(
        config_file(&app)?,
        serde_json::to_vec_pretty(&config).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    let manifest = Command::new(&executable)
        .args(["manifest", "update"])
        .output()
        .map_err(|e| format!("Initialisation du manifeste Ludusavi impossible : {e}"))?;
    if !manifest.status.success() {
        return Err(format!(
            "Ludusavi est installé, mais l'initialisation du manifeste a échoué : {}",
            String::from_utf8_lossy(&manifest.stderr)
        ));
    }
    Ok(save_manager_status(app))
}

#[tauri::command]
pub async fn download_playnite_exporter() -> Result<String, String> {
    let version = env!("CARGO_PKG_VERSION");
    let url = format!(
        "https://github.com/LeNomade75/game-launcher/releases/download/v{version}/GameLauncherCustomGamesExporter.pext"
    );
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(60))
        .user_agent(concat!("GameLauncher/", env!("CARGO_PKG_VERSION")))
        .redirect(reqwest::redirect::Policy::limited(5))
        .build()
        .map_err(|e| e.to_string())?;

    let response = client.get(&url).send().await.map_err(|e| e.to_string())?;
    if !response.status().is_success() {
        return Err(format!(
            "Plugin Playnite indisponible pour la release v{version} (HTTP {}). Vérifiez que le fichier .pext est publié dans cette release.",
            response.status()
        ));
    }

    let bytes = response.bytes().await.map_err(|e| e.to_string())?;
    if bytes.is_empty() || bytes.len() > 30 * 1024 * 1024 {
        return Err("Fichier du plugin Playnite vide ou trop volumineux.".to_string());
    }
    let dir = std::env::temp_dir().join("game-launcher-playnite");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let target = dir.join("GameLauncherCustomGamesExporter.pext");
    fs::write(&target, bytes).map_err(|e| e.to_string())?;
    Ok(target.to_string_lossy().to_string())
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
