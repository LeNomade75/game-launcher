//! Installs the Windows FFmpeg essentials build for the current user.
use tauri::AppHandle;

#[cfg(target_os = "windows")]
mod windows_install {
    use std::{
        env, fs,
        io::{Cursor, Read},
        path::{Component, Path, PathBuf},
        process::{Command, Stdio},
        time::Duration,
    };
    use tauri::{AppHandle, Manager};
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};

    // Prefer the versioned Windows x64 build on GitHub; keep Gyan.dev as a fallback.
    // The GitHub release page publishes this stable 9.1 GPL archive and its checksums.
    const FFMPEG_DOWNLOADS: [(&str, &str); 2] = [
        (
            "GitHub FFmpeg Builds",
            "https://github.com/FFmpeg-Builds/FFmpeg-Builds/releases/download/latest/ffmpeg-n9.1-latest-win64-gpl-9.1.zip",
        ),
        (
            "Gyan.dev",
            "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip",
        ),
    ];
    const MAX_ARCHIVE_BYTES: usize = 200 * 1024 * 1024;
    const MAX_EXTRACTED_BYTES: u64 = 500 * 1024 * 1024;
    const CREATE_NO_WINDOW: u32 = 0x08000000;

    fn ffmpeg_executable_works(executable: &Path) -> bool {
        if !executable.is_file() {
            return false;
        }
        let mut command = Command::new(executable);
        command.arg("-version").stdout(Stdio::null()).stderr(Stdio::null());
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
        command.status().map(|status| status.success()).unwrap_or(false)
    }

    fn add_to_process_path(directory: &Path) {
        let current = env::var_os("PATH").unwrap_or_default();
        let mut entries: Vec<PathBuf> = env::split_paths(&current)
            .filter(|entry| {
                !entry.to_string_lossy().eq_ignore_ascii_case(&directory.to_string_lossy())
            })
            .collect();
        // Put the verified executable first so an older/broken FFmpeg elsewhere
        // in PATH cannot shadow the installation we just checked.
        entries.insert(0, directory.to_path_buf());
        if let Ok(updated) = env::join_paths(entries) {
            env::set_var("PATH", updated);
        }
    }

    /// Verifies the actual executable, including when Explorer launched this process
    /// with an old PATH that does not contain the user's newly persisted PATH entries.
    pub fn ensure_available() -> bool {
        let mut candidates: Vec<PathBuf> = env::var_os("PATH")
            .map(|value| env::split_paths(&value).collect())
            .unwrap_or_default();

        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(environment) = hkcu.open_subkey("Environment") {
            if let Ok(user_path) = environment.get_value::<String, _>("Path") {
                for entry in user_path.split(';') {
                    let cleaned = entry.trim().trim_matches('"');
                    if !cleaned.is_empty() {
                        candidates.push(PathBuf::from(cleaned));
                    }
                }
            }
        }

        let mut seen = std::collections::HashSet::new();
        for directory in candidates {
            let key = directory.to_string_lossy().to_ascii_lowercase();
            if !seen.insert(key) {
                continue;
            }
            let executable = directory.join("ffmpeg.exe");
            if ffmpeg_executable_works(&executable) {
                add_to_process_path(&directory);
                return true;
            }
        }
        false
    }

    pub async fn install(app: &AppHandle) -> Result<String, String> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(240))
            .user_agent(concat!("GameLauncher/", env!("CARGO_PKG_VERSION")))
            .redirect(reqwest::redirect::Policy::limited(5))
            .build()
            .map_err(|e| format!("Initialisation du téléchargement FFmpeg impossible : {e}"))?;
        let mut archive_bytes = None;
        let mut download_errors = Vec::new();
        for (source, url) in FFMPEG_DOWNLOADS {
            let response = match client.get(url).send().await {
                Ok(response) => match response.error_for_status() {
                    Ok(response) => response,
                    Err(error) => {
                        download_errors.push(format!("{source} : {error}"));
                        continue;
                    }
                },
                Err(error) => {
                    download_errors.push(format!("{source} : {error}"));
                    continue;
                }
            };

            if response
                .content_length()
                .is_some_and(|size| size > MAX_ARCHIVE_BYTES as u64)
            {
                download_errors.push(format!("{source} : archive supérieure à la limite autorisée"));
                continue;
            }

            match response.bytes().await {
                Ok(bytes)
                    if !bytes.is_empty()
                        && bytes.len() <= MAX_ARCHIVE_BYTES
                        && bytes.starts_with(b"PK") =>
                {
                    archive_bytes = Some(bytes);
                    break;
                }
                Ok(_) => download_errors.push(format!(
                    "{source} : archive vide, invalide ou trop volumineuse"
                )),
                Err(error) => download_errors.push(format!("{source} : réception impossible : {error}")),
            }
        }
        let bytes = archive_bytes.ok_or_else(|| {
            format!(
                "Téléchargement de FFmpeg impossible depuis les deux sources (GitHub et Gyan.dev). {}",
                download_errors.join(" ; ")
            )
        })?;

        let install_dir = app.path().app_local_data_dir()
            .map_err(|e| format!("Dossier de données Game Launcher inaccessible : {e}"))?
            .join("tools").join("ffmpeg").join("bin");
        fs::create_dir_all(&install_dir)
            .map_err(|e| format!("Création du dossier FFmpeg impossible : {e}"))?;

        let mut archive = zip::ZipArchive::new(Cursor::new(bytes))
            .map_err(|e| format!("Archive FFmpeg invalide : {e}"))?;
        let mut extracted = 0u64;
        let mut ffmpeg_found = false;
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index)
                .map_err(|e| format!("Lecture de l’archive FFmpeg impossible : {e}"))?;
            let relative = match entry.enclosed_name() {
                Some(path) => path.to_path_buf(),
                None => continue,
            };
            let parts: Vec<_> = relative.components().collect();
            let Some(bin_index) = parts.iter().position(|part| {
                matches!(part, Component::Normal(name) if name.to_string_lossy().eq_ignore_ascii_case("bin"))
            }) else { continue };
            if entry.is_dir() || parts.len() <= bin_index + 1 { continue; }
            extracted = extracted.saturating_add(entry.size());
            if extracted > MAX_EXTRACTED_BYTES {
                return Err("Le contenu extrait de FFmpeg dépasse la limite autorisée.".into());
            }
            let mut output = PathBuf::from(&install_dir);
            for part in &parts[bin_index + 1..] {
                if let Component::Normal(name) = part { output.push(name); }
                else { return Err("Chemin inattendu dans l’archive FFmpeg.".into()); }
            }
            if let Some(parent) = output.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut file = fs::File::create(&output).map_err(|e| e.to_string())?;
            let mut copied = 0u64;
            let mut buffer = [0u8; 64 * 1024];
            loop {
                let read = entry.read(&mut buffer).map_err(|e| e.to_string())?;
                if read == 0 { break; }
                copied += read as u64;
                if copied > entry.size() || copied > MAX_EXTRACTED_BYTES {
                    return Err("Taille de fichier FFmpeg incohérente.".into());
                }
                std::io::Write::write_all(&mut file, &buffer[..read]).map_err(|e| e.to_string())?;
            }
            if output.file_name().and_then(|name| name.to_str())
                .map(|name| name.eq_ignore_ascii_case("ffmpeg.exe")).unwrap_or(false) {
                ffmpeg_found = true;
            }
        }
        if !ffmpeg_found {
            return Err("ffmpeg.exe est absent de l’archive téléchargée.".into());
        }

        let executable = install_dir.join("ffmpeg.exe");
        let check = std::process::Command::new(&executable).arg("-version")
            .output().map_err(|e| format!("FFmpeg installé mais impossible à lancer : {e}"))?;
        if !check.status.success() {
            return Err("La vérification de FFmpeg a échoué ; le PATH n’a pas été modifié.".into());
        }

        // Persist the tools directory in the current user's PATH (no administrator rights).
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let environment = hkcu.create_subkey("Environment")
            .map_err(|e| format!("Ouverture du PATH utilisateur impossible : {e}"))?.0;
        let mut user_path = environment.get_value::<String, _>("Path").unwrap_or_default();
        let already_present = user_path.split(';').any(|entry| {
            entry.trim().trim_matches('"').eq_ignore_ascii_case(&install_dir.to_string_lossy())
        });
        if !already_present {
            if !user_path.trim().is_empty() && !user_path.trim_end().ends_with(';') {
                user_path.push(';');
            }
            user_path.push_str(&install_dir.to_string_lossy());
            environment.set_value("Path", &user_path)
                .map_err(|e| format!("FFmpeg est installé, mais l’écriture du PATH utilisateur a échoué : {e}"))?;
        }

        // Update this process immediately so Replay works without restarting the launcher.
        let mut process_path = std::env::var_os("PATH").unwrap_or_default();
        let process_has_path = std::env::split_paths(&process_path)
            .any(|entry| entry.to_string_lossy().eq_ignore_ascii_case(&install_dir.to_string_lossy()));
        if !process_has_path {
            let mut entries: Vec<PathBuf> = std::env::split_paths(&process_path).collect();
            entries.push(install_dir.clone());
            process_path = std::env::join_paths(entries)
                .map_err(|e| format!("Mise à jour du PATH du processus impossible : {e}"))?;
            std::env::set_var("PATH", process_path);
        }
        if !ensure_available() {
            return Err(
                "FFmpeg a été extrait, mais sa vérification finale a échoué. L’installation ne sera pas considérée comme terminée.".into()
            );
        }
        crate::capture::reset_ffmpeg_probe();
        Ok(install_dir.to_string_lossy().to_string())
    }
}

#[cfg(target_os = "macos")]
fn macos_ensure_available() -> bool {
    use std::{collections::HashSet, env, path::PathBuf, process::Command};

    let mut candidates: Vec<PathBuf> = env::var_os("PATH")
        .map(|value| env::split_paths(&value).collect())
        .unwrap_or_default();
    candidates.extend([
        "/opt/homebrew/bin",
        "/opt/homebrew/opt/ffmpeg/bin",
        "/usr/local/bin",
        "/usr/local/opt/ffmpeg/bin",
        "/opt/local/bin",
        "/run/current-system/sw/bin",
        "/nix/var/nix/profiles/default/bin",
    ].into_iter().map(PathBuf::from));
    if let Some(home) = env::var_os("HOME") {
        candidates.push(PathBuf::from(home).join(".nix-profile/bin"));
    }

    let mut seen = HashSet::new();
    for directory in candidates {
        if !seen.insert(directory.to_string_lossy().to_ascii_lowercase()) {
            continue;
        }
        let executable = directory.join("ffmpeg");
        if !executable.is_file() {
            continue;
        }
        let works = Command::new(&executable)
            .arg("-version")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|status| status.success())
            .unwrap_or(false);
        if !works {
            continue;
        }

        // Finder-launched apps do not inherit shell dotfile PATH changes.
        // Put the working Homebrew/MacPorts/Nix directory first for all
        // subsequent Replay and clip-export FFmpeg commands.
        let current = env::var_os("PATH").unwrap_or_default();
        let mut entries: Vec<PathBuf> = env::split_paths(&current)
            .filter(|entry| {
                !entry.to_string_lossy().eq_ignore_ascii_case(&directory.to_string_lossy())
            })
            .collect();
        entries.insert(0, directory);
        if let Ok(updated) = env::join_paths(entries) {
            env::set_var("PATH", updated);
        }
        return true;
    }
    false
}

/// Checks FFmpeg by executing it, not merely by looking for a PATH entry.
pub fn is_available() -> bool {
    #[cfg(target_os = "windows")]
    {
        windows_install::ensure_available()
    }
    #[cfg(target_os = "macos")]
    {
        macos_ensure_available()
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("ffmpeg")
            .arg("-version")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|status| status.success())
            .unwrap_or(false)
    }
}

#[tauri::command]
pub async fn install_ffmpeg(app: AppHandle) -> Result<String, String> {
    #[cfg(target_os = "windows")]
    { windows_install::install(&app).await }
    #[cfg(not(target_os = "windows"))]
    { let _ = app; Err("L’installation automatique de FFmpeg est disponible uniquement sur Windows.".into()) }
}
