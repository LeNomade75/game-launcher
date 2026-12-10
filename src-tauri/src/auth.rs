use tauri::Emitter;
use serde::{Deserialize, Serialize};
use std::sync::{Mutex, OnceLock};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthStatus {
    pub authenticated: bool,
    pub email: Option<String>,
    pub user_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AuthUser {
    id: String,
    email: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AuthResponse {
    access_token: Option<String>,
    refresh_token: Option<String>,
    expires_in: Option<u64>,
    user: Option<AuthUser>,
    msg: Option<String>,
    message: Option<String>,
    error_description: Option<String>,
    error: Option<String>,
}

struct AuthSession {
    access_token: String,
    refresh_token: String,
    expires_at: u64,
    email: Option<String>,
    user_id: Option<String>,
}

static SESSION: OnceLock<Mutex<Option<AuthSession>>> = OnceLock::new();
static SESSION_REFRESH_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn session() -> &'static Mutex<Option<AuthSession>> {
    SESSION.get_or_init(|| Mutex::new(None))
}

fn refresh_token_entry(app: &tauri::AppHandle) -> Result<keyring::Entry, String> {
    let (base, _) = config(app)?;
    keyring::Entry::new("com.gamelauncher.supabase", &base)
        .map_err(|e| format!("Coffre sécurisé indisponible : {e}"))
}

fn persist_refresh_token(app: &tauri::AppHandle, token: &str) -> Result<(), String> {
    refresh_token_entry(app)?.set_password(token)
        .map_err(|e| format!("Impossible de protéger la session dans le coffre système : {e}"))
}

fn remove_persisted_refresh_token(app: &tauri::AppHandle) {
    if let Ok(entry) = refresh_token_entry(app) { let _ = entry.delete_credential(); }
}

fn now_unix() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs()).unwrap_or(0)
}

fn set_session(app: &tauri::AppHandle, body: AuthResponse) -> Result<AuthStatus, String> {
    let token = body.access_token.ok_or_else(|| "Supabase n'a pas retourné de jeton d'accès.".to_string())?;
    let refresh = body.refresh_token.ok_or_else(|| "Supabase n'a pas retourné de jeton de renouvellement.".to_string())?;
    let user = body.user.ok_or_else(|| "Supabase n'a pas retourné le profil utilisateur.".to_string())?;
    persist_refresh_token(app, &refresh)?;
    let result = AuthStatus { authenticated: true, email: user.email.clone(), user_id: Some(user.id.clone()) };
    *session().lock().map_err(|_| "Session indisponible".to_string())? = Some(AuthSession {
        access_token: token,
        refresh_token: refresh,
        expires_at: now_unix().saturating_add(body.expires_in.unwrap_or(3600)),
        email: user.email,
        user_id: Some(user.id),
    });
    Ok(result)
}

pub async fn restore_session(app: tauri::AppHandle) -> Result<AuthStatus, String> {
    // Supabase rotates refresh tokens. Serialize startup/background refreshes
    // and reuse an already restored in-memory session instead of rotating twice.
    let _refresh_guard = SESSION_REFRESH_LOCK.lock().await;
    if let Some(status) = session().lock().ok().and_then(|guard| guard.as_ref().filter(|s| s.expires_at > now_unix().saturating_add(90)).map(|s| AuthStatus {
        authenticated: true, email: s.email.clone(), user_id: s.user_id.clone()
    })) {
        return Ok(status);
    }
    let entry = refresh_token_entry(&app)?;
    let refresh = match entry.get_password() {
        Ok(value) => value,
        Err(keyring::Error::NoEntry) => return Ok(game_launcher_auth_status()),
        Err(error) => return Err(format!("Lecture du coffre sécurisé impossible : {error}")),
    };
    let (base, key) = config(&app)?;
    let response = reqwest::Client::new()
        .post(format!("{base}/auth/v1/token?grant_type=refresh_token"))
        .header("apikey", &key)
        .json(&serde_json::json!({ "refresh_token": refresh }))
        .send().await.map_err(|e| format!("Restauration de session impossible : {e}"))?;
    let status = response.status();
    let body: AuthResponse = response.json().await.unwrap_or(AuthResponse {
        access_token: None, refresh_token: None, expires_in: None, user: None,
        msg: None, message: None, error_description: None, error: None,
    });
    if !status.is_success() {
        // Keep the credential on transient server/rate-limit failures; delete it
        // only when Supabase explicitly rejects the refresh token.
        if status == reqwest::StatusCode::BAD_REQUEST || status == reqwest::StatusCode::UNAUTHORIZED {
            remove_persisted_refresh_token(&app);
        }
        return Err(parse_error(status, &body));
    }
    set_session(&app, body)
}

async fn ensure_valid_session(app: &tauri::AppHandle) -> Result<(String, String), String> {
    let needs_refresh = session().lock().map_err(|_| "Session indisponible".to_string())?
        .as_ref().map(|s| s.expires_at <= now_unix().saturating_add(90)).unwrap_or(true);
    if needs_refresh { restore_session(app.clone()).await?; }
    let guard = session().lock().map_err(|_| "Session indisponible".to_string())?;
    let current = guard.as_ref().ok_or_else(|| "Connectez-vous à votre compte Game Launcher.".to_string())?;
    Ok((current.access_token.clone(), current.user_id.clone().ok_or_else(|| "Identifiant du compte absent.".to_string())?))
}


fn config(app: &tauri::AppHandle) -> Result<(String, String), String> {
    let settings = crate::storage::load_settings(app);
    let base = settings.supabase_url.trim().trim_end_matches('/').to_string();
    let key = settings.supabase_anon_key.trim().to_string();
    if base.is_empty() || key.is_empty() {
        return Err("Configurez d'abord l'URL et la clé publique Supabase.".into());
    }
    Ok((base, key))
}

fn parse_error(status: reqwest::StatusCode, body: &AuthResponse) -> String {
    body.error_description.clone()
        .or(body.msg.clone())
        .or(body.message.clone())
        .or(body.error.clone())
        .unwrap_or_else(|| format!("Supabase Auth a répondu HTTP {status}"))
}

#[tauri::command]
pub async fn game_launcher_sign_up(
    app: tauri::AppHandle,
    email: String,
    password: String,
) -> Result<String, String> {
    let email = email.trim().to_lowercase();
    if !email.contains('@') || email.len() > 254 {
        return Err("Adresse e-mail invalide.".into());
    }
    if password.len() < 8 || password.len() > 128 {
        return Err("Le mot de passe doit contenir entre 8 et 128 caractères.".into());
    }
    let (base, key) = config(&app)?;
    let response = reqwest::Client::new()
        .post(format!("{base}/auth/v1/signup"))
        .query(&[("redirect_to", "gamelauncher://auth/callback")])
        .header("apikey", &key)
        .json(&serde_json::json!({"email": email, "password": password}))
        .send().await.map_err(|e| format!("Inscription impossible : {e}"))?;
    let status = response.status();
    let body: AuthResponse = response.json().await.unwrap_or(AuthResponse {
        access_token: None, refresh_token: None, expires_in: None, user: None, msg: None, message: None,
        error_description: None, error: None,
    });
    if !status.is_success() {
        return Err(parse_error(status, &body));
    }
    if let (Some(token), Some(user)) = (body.access_token, body.user) {
        let refresh_token = body.refresh_token.ok_or_else(|| "Supabase n'a pas retourné de jeton de renouvellement.".to_string())?;
        let expires_at = now_unix().saturating_add(body.expires_in.unwrap_or(3600));
        persist_refresh_token(&app, &refresh_token)?;
        *session().lock().map_err(|_| "Session indisponible".to_string())? =
            Some(AuthSession { access_token: token, refresh_token, expires_at, email: user.email, user_id: Some(user.id) });
        Ok("Compte créé et connexion effectuée.".into())
    } else {
        Ok("Compte créé. Vérifiez votre boîte e-mail pour confirmer l'adresse, puis connectez-vous.".into())
    }
}

#[tauri::command]
pub async fn game_launcher_sign_in(
    app: tauri::AppHandle,
    email: String,
    password: String,
) -> Result<AuthStatus, String> {
    let (base, key) = config(&app)?;
    let response = reqwest::Client::new()
        .post(format!("{base}/auth/v1/token?grant_type=password"))
        .header("apikey", &key)
        .json(&serde_json::json!({"email": email.trim(), "password": password}))
        .send().await.map_err(|e| format!("Connexion impossible : {e}"))?;
    let status = response.status();
    let body: AuthResponse = response.json().await.unwrap_or(AuthResponse {
        access_token: None, refresh_token: None, expires_in: None, user: None, msg: None, message: None,
        error_description: None, error: None,
    });
    if !status.is_success() {
        return Err(parse_error(status, &body));
    }
    set_session(&app, body)
}

#[tauri::command]
pub async fn game_launcher_restore_session(app: tauri::AppHandle) -> Result<AuthStatus, String> {
    restore_session(app).await
}

#[tauri::command]
pub fn game_launcher_auth_status() -> AuthStatus {
    match session().lock().ok().and_then(|s| s.as_ref().map(|v| AuthStatus {
        authenticated: true, email: v.email.clone(), user_id: v.user_id.clone()
    })) {
        Some(status) => status,
        None => AuthStatus { authenticated: false, email: None, user_id: None },
    }
}

#[tauri::command]
pub async fn game_launcher_sign_out(app: tauri::AppHandle) -> Result<(), String> {
    let current = session().lock().map_err(|_| "Session indisponible".to_string())?
        .take();
    if let Some(current) = current {
        if let Ok((base, key)) = config(&app) {
            let _ = reqwest::Client::new()
                .post(format!("{base}/auth/v1/logout?scope=local"))
                .header("apikey", key)
                .bearer_auth(current.access_token)
                .send().await;
        }
    }
    remove_persisted_refresh_token(&app);
    Ok(())
}

pub async fn handle_deep_link(app: tauri::AppHandle, raw_url: String) {
    let parsed = match url::Url::parse(&raw_url) {
        Ok(value) if value.scheme() == "gamelauncher" && value.host_str() == Some("auth") => value,
        _ => return,
    };
    let params: std::collections::HashMap<String, String> =
        url::form_urlencoded::parse(parsed.fragment().unwrap_or("").as_bytes())
            .into_owned().collect();
    if let Some(error) = params.get("error_description").or_else(|| params.get("error")) {
        eprintln!("Game Launcher email confirmation failed: {error}");
        return;
    }
    let Some(token) = params.get("access_token").cloned() else { return; };
    let refresh_token = params.get("refresh_token").cloned().unwrap_or_default();
    let expires_in = params.get("expires_in").and_then(|v| v.parse::<u64>().ok()).unwrap_or(3600);
    if !refresh_token.is_empty() { let _ = persist_refresh_token(&app, &refresh_token); }
    let Ok((base, key)) = config(&app) else { return; };
    let response = reqwest::Client::new()
        .get(format!("{base}/auth/v1/user"))
        .header("apikey", key)
        .bearer_auth(&token)
        .send().await;
    let Ok(response) = response else { return; };
    if !response.status().is_success() { return; }
    let Ok(user) = response.json::<AuthUser>().await else { return; };
    if let Ok(mut guard) = session().lock() {
        *guard = Some(AuthSession {
            access_token: token,
            refresh_token,
            expires_at: now_unix().saturating_add(expires_in),
            email: user.email,
            user_id: Some(user.id),
        });
    }
}

#[tauri::command]
pub async fn game_launcher_resend_confirmation(
    app: tauri::AppHandle,
    email: String,
) -> Result<String, String> {
    let email = email.trim().to_lowercase();
    if !email.contains('@') || email.len() > 254 {
        return Err("Adresse e-mail invalide.".into());
    }
    let (base, key) = config(&app)?;
    let response = reqwest::Client::new()
        .post(format!("{base}/auth/v1/resend"))
        .header("apikey", &key)
        .json(&serde_json::json!({
            "type": "signup",
            "email": email,
            "options": { "email_redirect_to": "gamelauncher://auth/callback" }
        }))
        .send().await.map_err(|e| format!("Envoi impossible : {e}"))?;
    let status = response.status();
    if status.is_success() {
        Ok("Un nouveau lien de confirmation a été envoyé. Vérifiez votre boîte e-mail.".into())
    } else {
        let body = response.text().await.unwrap_or_default();
        Err(format!("Supabase a répondu HTTP {status} : {body}"))
    }
}



fn public_art_url(value: &str) -> String {
    let clean = value.trim();
    if clean.starts_with("https://") || clean.starts_with("http://") { clean.to_string() } else { String::new() }
}

fn steam_asset_url(appid: &str, asset_path: &str) -> String {
    let path = asset_path.trim().trim_start_matches('/');
    if path.is_empty() { return String::new(); }
    if path.starts_with("https://") || path.starts_with("http://") { return path.to_string(); }
    format!("https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/{appid}/{path}")
}

fn has_hashed_steam_asset(value: &str, appid: &str) -> bool {
    let marker = format!("/steam/apps/{appid}/");
    value.split_once(&marker).map(|(_, tail)| {
        tail.split('/').next().map(|part| part.len() >= 20 && !part.contains('.')).unwrap_or(false)
    }).unwrap_or(false)
}

async fn steam_store_metadata(appid: &str) -> Option<(String, String, String, String, String)> {
    let app_id = appid.parse::<u32>().ok()?;
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .user_agent("GameLauncher/2.0")
        .build().ok()?;

    // Steam's Store Browse endpoint returns the current hash-based asset paths.
    // Guessing /{appid}/header.jpg or /library_hero_2x.jpg breaks for newer games.
    let input = serde_json::json!({
        "ids": [{ "appid": app_id }],
        "context": { "language": "french", "country_code": "FR", "steam_realm": 1 },
        "data_request": { "include_assets": true }
    });
    let browse = client.get("https://api.steampowered.com/IStoreBrowseService/GetItems/v1/")
        .query(&[("input_json", input.to_string())])
        .send().await.ok()?;
    if browse.status().is_success() {
        if let Ok(json) = browse.json::<serde_json::Value>().await {
            if let Some(item) = json.get("response")
                .and_then(|v| v.get("store_items"))
                .and_then(|v| v.as_array())
                .and_then(|items| items.first())
            {
                let name = item.get("name").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
                let assets = item.get("assets");
                let asset = |keys: &[&str]| -> String {
                    keys.iter().find_map(|key| assets.and_then(|a| a.get(*key)).and_then(|v| v.as_str()))
                        .map(|path| steam_asset_url(appid, path)).unwrap_or_default()
                };
                let hero = asset(&["library_hero_2x", "library_hero", "page_background"]);
                let logo = asset(&["logo", "library_logo"]);
                let cover = asset(&["library_capsule_2x", "library_capsule", "header"]);
                let icon = asset(&["header"]);
                if !name.is_empty() || !hero.is_empty() || !cover.is_empty() {
                    return Some((name, hero, logo, cover, icon));
                }
            }
        }
    }

    // Fallback for older/limited Store Browse responses.
    let response = client.get("https://store.steampowered.com/api/appdetails/")
        .query(&[("appids", appid), ("l", "french")])
        .send().await.ok()?;
    if !response.status().is_success() { return None; }
    let json: serde_json::Value = response.json().await.ok()?;
    let data = json.get(appid)?.get("data")?;
    if !json.get(appid)?.get("success")?.as_bool()? { return None; }
    let name = data.get("name")?.as_str()?.trim().to_string();
    let header = data.get("header_image").and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let background = data.get("background_raw").or_else(|| data.get("background"))
        .and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    if name.is_empty() && header.is_empty() { None }
    else { Some((name, background, String::new(), header.clone(), header)) }
}

#[derive(serde::Serialize)]
struct CloudDevice<'a> {
    user_id: &'a str,
    device_id: &'a str,
    device_name: &'a str,
    last_seen_at: chrono::DateTime<chrono::Utc>,
}

#[derive(serde::Serialize)]
struct CloudSession {
    user_id: String,
    session_id: String,
    device_id: String,
    game_id: String,
    game_name: String,
    hero_url: String,
    logo_url: String,
    cover_url: String,
    icon_url: String,
    started_at: chrono::DateTime<chrono::Utc>,
    ended_at: chrono::DateTime<chrono::Utc>,
    duration_seconds: i64,
}

#[derive(serde::Deserialize)]
struct CloudSessionRow {
    session_id: String,
    device_id: String,
    game_id: String,
    game_name: String,
    hero_url: String,
    logo_url: String,
    cover_url: String,
    icon_url: String,
    started_at: String,
    duration_seconds: i64,
}

#[derive(serde::Deserialize)]
struct CloudDeviceRow {
    device_id: String,
    device_name: String,
}


// Use the watcher's identity helper so device filtering and cloud sync cannot drift.
fn cloud_device_identity(configured_name: &str) -> (String, String) {
    crate::watcher::local_device_identity(configured_name)
}

pub async fn sync_play_sessions(app: tauri::AppHandle) -> Result<usize, String> {
    let (base, key) = config(&app)?;
    let (token, user_id) = ensure_valid_session(&app).await?;

    let mut settings = crate::storage::load_settings(&app);
    let (device_id, device_name) = cloud_device_identity(&settings.device_name);
    let client = reqwest::Client::new();
    let headers = |request: reqwest::RequestBuilder| {
        request.header("apikey", &key).bearer_auth(&token)
    };

    let device = CloudDevice {
        user_id: &user_id,
        device_id: &device_id,
        device_name: &device_name,
        last_seen_at: chrono::Utc::now(),
    };
    let device_response = headers(client.post(format!("{base}/rest/v1/gl_devices?on_conflict=user_id,device_id")))
        .header("Content-Type", "application/json")
        .header("Prefer", "resolution=merge-duplicates,return=minimal")
        .json(&device)
        .send().await.map_err(|e| format!("Enregistrement de l'appareil impossible : {e}"))?;
    if !device_response.status().is_success() {
        let status = device_response.status();
        let body = device_response.text().await.unwrap_or_default();
        return Err(format!("Supabase gl_devices HTTP {status} : {body}"));
    }

    // Resolve game names and public artwork before uploading. Local filesystem paths
    // are intentionally excluded: only http(s) URLs can be used on another PC.
    let local_games = crate::commands::get_games(app.clone());
    let local_by_id: std::collections::HashMap<String, crate::models::Game> =
        local_games.into_iter().map(|game| (game.id.clone(), game)).collect();

    let mut steam_metadata_cache = std::collections::HashMap::<String, (String, String, String, String, String)>::new();
    for item in &mut settings.tracked_sessions {
        if let Some(custom) = settings.custom_games.iter().find(|game| game.id == item.game_id) {
            if let Some(url) = custom.hero_url.as_deref() { item.hero_url = public_art_url(url); }
            if let Some(url) = custom.cover_url.as_deref() { item.cover_url = public_art_url(url); }
        }
        if let Some(hero) = settings.custom_heroes.get(&item.game_id) {
            let url = public_art_url(hero);
            if !url.is_empty() { item.hero_url = url; }
        }
        if let Some(game) = local_by_id.get(&item.game_id) {
            if !game.name.trim().is_empty() { item.game_name = game.name.clone(); }
            if item.hero_url.is_empty() { item.hero_url = public_art_url(&game.hero_url); }
            if item.logo_url.is_empty() { item.logo_url = public_art_url(&game.logo_url); }
            if item.cover_url.is_empty() { item.cover_url = public_art_url(&game.cover_url); }
            if item.icon_url.is_empty() { item.icon_url = public_art_url(&game.icon_url); }
        }
        if item.game_id.parse::<u32>().is_ok() {
            let needs_steam_assets =
                !has_hashed_steam_asset(&item.hero_url, &item.game_id)
                && !has_hashed_steam_asset(&item.cover_url, &item.game_id)
                && !has_hashed_steam_asset(&item.icon_url, &item.game_id);
            let needs_steam_name =
                item.game_name.trim().is_empty()
                || item.game_name.trim() == format!("Jeu {}", item.game_id);
            if needs_steam_assets || needs_steam_name {
                let metadata = if let Some(cached) = steam_metadata_cache.get(&item.game_id) {
                    Some(cached.clone())
                } else {
                    let fetched = steam_store_metadata(&item.game_id).await;
                    if let Some(value) = fetched.as_ref() {
                        steam_metadata_cache.insert(item.game_id.clone(), value.clone());
                    }
                    fetched
                };
                if let Some((name, hero, logo, cover, icon)) = metadata {
                    if !name.is_empty() { item.game_name = name; }
                    if !hero.is_empty() { item.hero_url = hero; }
                    if !logo.is_empty() { item.logo_url = logo; }
                    if !cover.is_empty() { item.cover_url = cover; }
                    if !icon.is_empty() { item.icon_url = icon; }
                }
            }
            // Legacy CDN fallbacks are only used when Store Browse has no artwork.
            let (hero, logo, cover, icon) = crate::steam_local::steam_cdn_urls(&item.game_id);
            if item.hero_url.is_empty() { item.hero_url = hero; }
            if item.logo_url.is_empty() { item.logo_url = logo; }
            if item.cover_url.is_empty() { item.cover_url = cover; }
            if item.icon_url.is_empty() { item.icon_url = icon; }
        }
    }

    // Give legacy local sessions stable identifiers before uploading.
    for item in &mut settings.tracked_sessions {
        if item.device_id.is_empty() { item.device_id = device_id.clone(); }
        if item.device_name.is_empty() { item.device_name = device_name.clone(); }
        if item.session_id.is_empty() {
            item.session_id = format!("{:016x}", item.started_at ^ item.game_id.bytes().fold(0u64, |h,b| h.wrapping_mul(31).wrapping_add(b as u64)));
        }
    }

    let payload: Vec<CloudSession> = settings.tracked_sessions.iter().filter_map(|item| {
        let started = chrono::DateTime::<chrono::Utc>::from_timestamp(item.started_at as i64, 0)?;
        let duration = (item.duration_mins as i64).saturating_mul(60);
        let ended = started + chrono::Duration::seconds(duration);
        Some(CloudSession {
            user_id: user_id.clone(),
            session_id: item.session_id.clone(),
            device_id: item.device_id.clone(),
            game_id: item.game_id.clone(),
            game_name: item.game_name.clone(),
            hero_url: public_art_url(&item.hero_url),
            logo_url: public_art_url(&item.logo_url),
            cover_url: public_art_url(&item.cover_url),
            icon_url: public_art_url(&item.icon_url),
            started_at: started,
            ended_at: ended,
            duration_seconds: duration,
        })
    }).collect();

    if !payload.is_empty() {
        let response = headers(client.post(format!("{base}/rest/v1/gl_play_sessions?on_conflict=user_id,session_id")))
            .header("Content-Type", "application/json")
            .header("Prefer", "resolution=merge-duplicates,return=minimal")
            .json(&payload)
            .send().await.map_err(|e| format!("Envoi des sessions impossible : {e}"))?;
        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(format!("Supabase gl_play_sessions HTTP {status} : {body}"));
        }
    }

    let devices_response = headers(client.get(format!("{base}/rest/v1/gl_devices?select=device_id,device_name")))
        .send().await.map_err(|e| format!("Lecture des appareils impossible : {e}"))?;
    if !devices_response.status().is_success() {
        let status = devices_response.status();
        let body = devices_response.text().await.unwrap_or_default();
        return Err(format!("Lecture gl_devices HTTP {status} : {body}"));
    }
    let devices: Vec<CloudDeviceRow> = devices_response.json().await
        .map_err(|e| format!("Réponse gl_devices invalide : {e}"))?;
    let device_names: std::collections::HashMap<String, String> =
        devices.into_iter().map(|d| (d.device_id, d.device_name)).collect();

    // PostgREST may cap responses below the requested limit. Read the full
    // account history in deterministic pages so old sessions are not omitted.
    const SESSION_PAGE_SIZE: usize = 1000;
    let mut remote: Vec<CloudSessionRow> = Vec::new();
    let mut offset = 0usize;
    loop {
        let url = format!(
            "{base}/rest/v1/gl_play_sessions?select=session_id,device_id,game_id,game_name,hero_url,logo_url,cover_url,icon_url,started_at,duration_seconds&order=started_at.desc,session_id.asc&limit={SESSION_PAGE_SIZE}&offset={offset}"
        );
        let response = headers(client.get(url))
            .send().await.map_err(|e| format!("Lecture de l'historique impossible : {e}"))?;
        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(format!("Lecture gl_play_sessions HTTP {status} : {body}"));
        }
        let mut page: Vec<CloudSessionRow> = response.json().await
            .map_err(|e| format!("Réponse gl_play_sessions invalide : {e}"))?;
        let page_len = page.len();
        remote.append(&mut page);
        if page_len < SESSION_PAGE_SIZE {
            break;
        }
        offset = offset.saturating_add(page_len);
    }

    let mut imported = 0usize;
    let mut updated = 0usize;
    for row in remote {
        let Ok(started) = chrono::DateTime::parse_from_rfc3339(&row.started_at) else { continue; };
        let started_at = started.timestamp().max(0) as u64;
        let local = started.with_timezone(&chrono::Local);
        let mins = (row.duration_seconds.max(0) as u64 / 60).min(u32::MAX as u64) as u32;
        let game_id = row.game_id;
        let date = local.format("%Y-%m-%d").to_string();
        let device_name = device_names.get(&row.device_id).cloned().unwrap_or_else(|| row.device_id.clone());
        let existing_index = settings.tracked_sessions.iter().position(|session| session.session_id == row.session_id);

        if let Some(index) = existing_index {
            let existing = &mut settings.tracked_sessions[index];
            let mut changed = false;
            let delta = mins.saturating_sub(existing.duration_mins);
            if delta > 0 {
                let daily = settings.game_daily_playtime.entry(game_id.clone()).or_default();
                let day_minutes = daily.entry(date.clone()).or_insert(0);
                *day_minutes = day_minutes.saturating_add(delta);
                changed = true;
            }
            if existing.duration_mins < mins { existing.duration_mins = mins; }
            // The cloud row owns the device identity. A local legacy copy can
            // have an empty or stale device ID until the first successful sync.
            if !row.device_id.is_empty() && existing.device_id != row.device_id {
                existing.device_id = row.device_id.clone();
                changed = true;
            }
            if existing.date != date {
                existing.date = date.clone();
                changed = true;
            }
            let start_time = local.format("%H:%M").to_string();
            if existing.start_time != start_time {
                existing.start_time = start_time;
                changed = true;
            }
            if existing.started_at != started_at {
                existing.started_at = started_at;
                changed = true;
            }
            if !row.game_name.is_empty() && existing.game_name != row.game_name { existing.game_name = row.game_name; changed = true; }
            if !row.hero_url.is_empty() && existing.hero_url != row.hero_url { existing.hero_url = row.hero_url; changed = true; }
            if !row.logo_url.is_empty() && existing.logo_url != row.logo_url { existing.logo_url = row.logo_url; changed = true; }
            if !row.cover_url.is_empty() && existing.cover_url != row.cover_url { existing.cover_url = row.cover_url; changed = true; }
            if !row.icon_url.is_empty() && existing.icon_url != row.icon_url { existing.icon_url = row.icon_url; changed = true; }
            if !device_name.is_empty() && existing.device_name != device_name { existing.device_name = device_name; changed = true; }
            if changed { updated += 1; }
        } else {
            let daily = settings.game_daily_playtime.entry(game_id.clone()).or_default();
            let day_minutes = daily.entry(date.clone()).or_insert(0);
            *day_minutes = day_minutes.saturating_add(mins);
            settings.tracked_sessions.push(crate::models::PlaySession {
                session_id: row.session_id,
                device_name,
                device_id: row.device_id,
                game_id: game_id.clone(),
                game_name: row.game_name,
                hero_url: row.hero_url,
                logo_url: row.logo_url,
                cover_url: row.cover_url,
                icon_url: row.icon_url,
                date,
                start_time: local.format("%H:%M").to_string(),
                duration_mins: mins,
                started_at,
            });
            imported += 1;
        }
        let last_played = settings.game_last_played.entry(game_id).or_insert(0);
        *last_played = (*last_played).max(started_at.saturating_add(row.duration_seconds.max(0) as u64));
    }
    if imported > 0 || updated > 0 || !payload.is_empty() {
        crate::storage::save_settings_to_disk(&app, &settings)?;
    }
    if imported > 0 || updated > 0 {
        let _ = app.emit("playtime-updated", ());
    }
    Ok(imported + updated)
}

#[tauri::command]
pub async fn game_launcher_sync_now(app: tauri::AppHandle) -> Result<String, String> {
    let imported = sync_play_sessions(app).await?;
    Ok(format!("Synchronisation terminée. {imported} session(s) ajoutée(s) ou actualisée(s) depuis le cloud."))
}

#[tauri::command]
pub async fn game_launcher_reset_cloud_playtime_data(app: tauri::AppHandle) -> Result<String, String> {
    let (base, key) = config(&app)?;
    let (token, user_id) = ensure_valid_session(&app).await?;
    let client = reqwest::Client::new();
    for table in ["gl_play_sessions", "gl_devices"] {
        let response = client.delete(format!("{base}/rest/v1/{table}?user_id=eq.{user_id}"))
            .header("apikey", &key).bearer_auth(&token).send().await
            .map_err(|e| format!("Suppression cloud impossible : {e}"))?;
        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(format!("Supabase {table} HTTP {status} : {body}"));
        }
    }
    Ok("Historique cloud et appareils synchronisés supprimés pour ce compte.".into())
}
