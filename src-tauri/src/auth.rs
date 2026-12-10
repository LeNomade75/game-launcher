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
static PLAYTIME_SYNC_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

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

#[derive(serde::Serialize)]
struct CloudDeviceGameStat {
    user_id: String,
    device_id: String,
    game_id: String,
    game_name: String,
    source: String,
    playtime_minutes: u64,
    playtime_2weeks_minutes: u64,
    last_played: u64,
    hero_url: String,
    logo_url: String,
    cover_url: String,
    icon_url: String,
    captured_at: u64,
}

#[derive(serde::Deserialize)]
struct CloudDeviceGameStatKeyRow {
    game_id: String,
}

#[derive(serde::Deserialize)]
struct CloudDeviceGameStatRow {
    device_id: String,
    game_id: String,
    game_name: String,
    source: String,
    playtime_minutes: u64,
    playtime_2weeks_minutes: u64,
    last_played: u64,
    hero_url: String,
    logo_url: String,
    cover_url: String,
    icon_url: String,
    captured_at: u64,
}

// Split data imported by the previous sync implementation. This migration runs once.
// A session's device_id is the ownership boundary; only this machine's sessions stay
// in tracked_sessions and only their minutes remain in the local daily aggregates.
pub(crate) fn migrate_legacy_session_ownership(
    settings: &mut crate::models::AppSettings,
    current_device_id: &str,
    current_device_name: &str,
) -> bool {
    if settings.session_ownership_migrated {
        return false;
    }

    let mut local_sessions = Vec::new();
    let mut remote_by_id: std::collections::HashMap<String, crate::models::PlaySession> =
        std::collections::HashMap::new();

    for mut session in settings.tracked_sessions.drain(..) {
        if session.device_id.trim().is_empty() || session.device_id == current_device_id {
            if session.device_id.trim().is_empty() {
                session.device_id = current_device_id.to_string();
            }
            if session.device_name.trim().is_empty() {
                session.device_name = current_device_name.to_string();
            }
            if session.session_id.trim().is_empty() {
                let game_hash = session.game_id.bytes().fold(0u64, |hash, byte| {
                    hash.wrapping_mul(31).wrapping_add(byte as u64)
                });
                session.session_id = format!("{:016x}", session.started_at ^ game_hash);
            }
            local_sessions.push(session);
        } else {
            let remove_day = if let Some(days) =
                settings.game_daily_playtime.get_mut(&session.game_id) {
                if let Some(minutes) = days.get_mut(&session.date) {
                    *minutes = minutes.saturating_sub(session.duration_mins);
                    *minutes == 0
                } else {
                    false
                }
            } else {
                false
            };
            if remove_day {
                if let Some(days) = settings.game_daily_playtime.get_mut(&session.game_id) {
                    days.remove(&session.date);
                }
            }
            let remove_game = settings.game_daily_playtime
                .get(&session.game_id).map(|days| days.is_empty()).unwrap_or(false);
            if remove_game {
                settings.game_daily_playtime.remove(&session.game_id);
            }
            if !session.session_id.is_empty() {
                remote_by_id.insert(session.session_id.clone(), session);
            }
        }
    }

    for session in settings.synced_sessions.drain(..) {
        if session.device_id == current_device_id {
            if !local_sessions.iter().any(|local| local.session_id == session.session_id) {
                local_sessions.push(session);
            }
        } else if !session.session_id.is_empty() {
            remote_by_id.entry(session.session_id.clone()).or_insert(session);
        }
    }

    let mut local_seen = std::collections::HashSet::new();
    local_sessions.retain(|session| local_seen.insert(session.session_id.clone()));
    settings.tracked_sessions = local_sessions;
    settings.synced_sessions = remote_by_id.into_values().collect();

    // Remote imports previously updated this map. Rebuild the last-played cache
    // using only sessions owned by this computer; Steam's localconfig is read separately.
    settings.game_last_played.clear();
    for session in &settings.tracked_sessions {
        let ended = session.started_at
            .saturating_add((session.duration_mins as u64).saturating_mul(60));
        let current = settings.game_last_played.entry(session.game_id.clone()).or_insert(0);
        *current = (*current).max(ended);
    }

    settings.session_ownership_migrated = true;
    true
}

fn build_local_device_game_stats(
    app: &tauri::AppHandle,
    settings: &crate::models::AppSettings,
    device_id: &str,
    device_name: &str,
    active_game_ids: &std::collections::HashSet<String>,
) -> Vec<CloudDeviceGameStat> {
    let now = chrono::Utc::now().timestamp().max(0) as u64;
    // A close event for one game may happen while another is still running.
    // Do not publish a possibly stale Steam localconfig value for that active game.
    let games = crate::commands::get_games(app.clone());
    let by_id: std::collections::HashMap<String, crate::models::Game> =
        games.into_iter().map(|game| (game.id.clone(), game)).collect();
    let mut stats = std::collections::HashMap::<String, CloudDeviceGameStat>::new();

    for game in by_id.values() {
        if active_game_ids.contains(&game.id) {
            continue;
        }
        stats.insert(game.id.clone(), CloudDeviceGameStat {
            user_id: String::new(),
            device_id: device_id.to_string(),
            game_id: game.id.clone(),
            game_name: game.name.clone(),
            source: game.source.clone(),
            playtime_minutes: game.playtime_minutes,
            // Recent-period UI is session-only; do not publish Steam's 14-day counter.
            playtime_2weeks_minutes: 0,
            last_played: game.last_played,
            hero_url: public_art_url(&game.hero_url),
            logo_url: public_art_url(&game.logo_url),
            cover_url: public_art_url(&game.cover_url),
            icon_url: public_art_url(&game.icon_url),
            captured_at: now,
        });
    }

    // Read every Steam AppID from this installation's localconfig, including games
    // no longer installed. The counters are snapshots owned by this PC.
    if let (Some(steam_path), Some(account)) = (
        crate::steam_local::detect_steam_path(),
        crate::steam_local::detect_active_steam_account(),
    ) {
        for (game_id, playtime) in
            crate::steam_local::read_local_playtime(&steam_path, account.account_id)
        {
            if active_game_ids.contains(&game_id) {
                continue;
            }
            let entry = stats.entry(game_id.clone()).or_insert_with(|| CloudDeviceGameStat {
                user_id: String::new(),
                device_id: device_id.to_string(),
                game_id: game_id.clone(),
                game_name: format!("AppID {game_id}"),
                source: "steam".to_string(),
                playtime_minutes: 0,
                playtime_2weeks_minutes: 0,
                last_played: 0,
                hero_url: String::new(),
                logo_url: String::new(),
                cover_url: String::new(),
                icon_url: String::new(),
                captured_at: now,
            });
            entry.playtime_minutes = playtime.playtime_minutes;
            // Keep Steam data strictly cumulative. All periods use Game Launcher sessions.
            entry.playtime_2weeks_minutes = 0;
            entry.last_played = entry.last_played.max(playtime.last_played);
            if let Some(game) = by_id.get(&game_id) {
                entry.game_name = game.name.clone();
                entry.hero_url = public_art_url(&game.hero_url);
                entry.logo_url = public_art_url(&game.logo_url);
                entry.cover_url = public_art_url(&game.cover_url);
                entry.icon_url = public_art_url(&game.icon_url);
            }
            entry.captured_at = now;
        }
    }

    // Keep historical non-Steam games in the per-device snapshot even after uninstall.
    let mut launcher_session_minutes = std::collections::HashMap::<String, u64>::new();
    for session in settings.tracked_sessions.iter()
        .filter(|session| session.session_id.starts_with("gl_")) {
        if active_game_ids.contains(&session.game_id) {
            continue;
        }
        let entry = stats.entry(session.game_id.clone()).or_insert_with(|| CloudDeviceGameStat {
            user_id: String::new(),
            device_id: device_id.to_string(),
            game_id: session.game_id.clone(),
            game_name: session.game_name.clone(),
            source: if session.game_id.parse::<u32>().is_ok() {
                "steam".to_string()
            } else if session.game_id.starts_with("playnite_") {
                "playnite".to_string()
            } else {
                "local".to_string()
            },
            playtime_minutes: 0,
            playtime_2weeks_minutes: 0,
            last_played: 0,
            hero_url: public_art_url(&session.hero_url),
            logo_url: public_art_url(&session.logo_url),
            cover_url: public_art_url(&session.cover_url),
            icon_url: public_art_url(&session.icon_url),
            captured_at: now,
        });
        if entry.game_name.is_empty() || entry.game_name.starts_with("AppID ") {
            entry.game_name = session.game_name.clone();
        }
        entry.last_played = entry.last_played.max(
            session.started_at.saturating_add((session.duration_mins as u64).saturating_mul(60))
        );
        let session_total = launcher_session_minutes.entry(session.game_id.clone()).or_insert(0);
        *session_total = session_total.saturating_add(session.duration_mins as u64);
        if entry.hero_url.is_empty() { entry.hero_url = public_art_url(&session.hero_url); }
        if entry.logo_url.is_empty() { entry.logo_url = public_art_url(&session.logo_url); }
        if entry.cover_url.is_empty() { entry.cover_url = public_art_url(&session.cover_url); }
        if entry.icon_url.is_empty() { entry.icon_url = public_art_url(&session.icon_url); }
    }

    // Only device-owned local launchers use watcher sessions as a lifetime fallback.
    // Steam and imported Playnite totals are already cumulative shared snapshots.
    for (game_id, tracked_minutes) in launcher_session_minutes {
        if active_game_ids.contains(&game_id) { continue; }
        let entry = stats.entry(game_id.clone()).or_insert_with(|| CloudDeviceGameStat {
            user_id: String::new(),
            device_id: device_id.to_string(),
            game_id: game_id.clone(),
            game_name: by_id.get(&game_id).map(|game| game.name.clone())
                .unwrap_or_else(|| format!("Jeu {game_id}")),
            source: if game_id.parse::<u32>().is_ok() {
                "steam".to_string()
            } else if game_id.starts_with("playnite_") {
                "playnite".to_string()
            } else {
                "local".to_string()
            },
            playtime_minutes: 0,
            playtime_2weeks_minutes: 0,
            last_played: 0,
            hero_url: String::new(),
            logo_url: String::new(),
            cover_url: String::new(),
            icon_url: String::new(),
            captured_at: now,
        });
        if entry.source != "steam" && entry.source != "playnite" {
            entry.playtime_minutes = entry.playtime_minutes.max(tracked_minutes);
        }
        entry.captured_at = now;
    }

    for stat in stats.values_mut() {
        stat.user_id.clear();
        if stat.game_name.trim().is_empty()
            || stat.game_name.starts_with("AppID ")
            || stat.game_name.starts_with("Jeu ") {
            stat.game_name = settings.steam_app_name_cache.get(&stat.game_id).cloned()
                .or_else(|| by_id.get(&stat.game_id).map(|game| game.name.clone()))
                .unwrap_or_else(|| format!("AppID {}", stat.game_id));
        }
    }
    let mut out: Vec<_> = stats.into_values().collect();
    out.sort_by(|a, b| a.game_name.to_lowercase().cmp(&b.game_name.to_lowercase()));
    let _ = device_name;
    out
}

/// Same deterministic identity algorithm as the watcher, kept here so cloud
/// authentication does not depend on the watcher's module visibility.
fn cloud_device_identity(configured_name: &str) -> (String, String) {
    let detected_name = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "Game Launcher PC".to_string());
    let identity_name = detected_name.clone();
    let name = if configured_name.trim().is_empty() {
        detected_name
    } else {
        configured_name.trim().to_string()
    };
    let user = std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_default();
    let mut hash = 0xcbf29ce484222325u64;
    for part in [&identity_name.to_ascii_lowercase(), &user.to_ascii_lowercase()] {
        for byte in part.as_bytes() {
            hash ^= *byte as u64;
            hash = hash.wrapping_mul(0x100000001b3);
        }
        hash ^= 0xff;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    (format!("{hash:016x}"), name)
}

pub async fn sync_play_sessions(app: tauri::AppHandle) -> Result<usize, String> {
    // Close-triggered, idle and manual syncs can overlap. Serialize them so older
    // snapshots cannot overwrite a newer sync started by another trigger.
    let _sync_guard = PLAYTIME_SYNC_LOCK.lock().await;
    let (base, key) = config(&app)?;
    let (token, user_id) = ensure_valid_session(&app).await?;

    let mut settings = crate::storage::load_settings(&app);
    let (device_id, device_name) = cloud_device_identity(&settings.device_name);
    let migrated = migrate_legacy_session_ownership(&mut settings, &device_id, &device_name);
    if migrated {
        crate::storage::save_settings_to_disk(&app, &settings)?;
    }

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

    // Load this installation's catalogue. Only sessions explicitly created by
    // the Game Launcher watcher are eligible for dated activity and cloud upload.
    let local_games = crate::commands::get_games(app.clone());
    let local_by_id: std::collections::HashMap<String, crate::models::Game> =
        local_games.iter().cloned().map(|game| (game.id.clone(), game)).collect();

    // Only closed games are eligible for a cloud publication. A different game may
    // still be running when this close-triggered sync starts.
    let active_game_ids: std::collections::HashSet<String> =
        crate::commands::collect_running_games_and_pids(&app).0.into_iter().collect();

    // Upload this device's own complete counter snapshot. Steam lifetime values come
    // from this installation's localconfig; non-Steam values come from local sessions.
    let mut local_stats = build_local_device_game_stats(
        &app,
        &settings,
        &device_id,
        &device_name,
        &active_game_ids,
    );
    for stat in &mut local_stats {
        stat.user_id = user_id.clone();
    }

    // Read the previous full snapshot for this device. After successful upserts,
    // stale IDs can be removed (for example after promoting a local game to its
    // stable Playnite UUID). Active games are retained until their own close event.
    let existing_stats_response = headers(client.get(format!(
        "{base}/rest/v1/gl_device_game_stats?select=game_id&device_id=eq.{device_id}"
    )))
        .send().await.map_err(|e| format!("Lecture des anciens snapshots appareil impossible : {e}"))?;
    if !existing_stats_response.status().is_success() {
        let status = existing_stats_response.status();
        let body = existing_stats_response.text().await.unwrap_or_default();
        return Err(format!("Lecture des snapshots appareil HTTP {status} : {body}"));
    }
    let existing_stat_keys: Vec<CloudDeviceGameStatKeyRow> = existing_stats_response.json().await
        .map_err(|e| format!("Réponse des clés de snapshots invalide : {e}"))?;

    let mut snapshot_pages = 0usize;
    for page in local_stats.chunks(250) {
        if page.is_empty() { continue; }
        let response = headers(client.post(format!(
            "{base}/rest/v1/gl_device_game_stats?on_conflict=user_id,device_id,game_id"
        )))
            .header("Content-Type", "application/json")
            .header("Prefer", "resolution=merge-duplicates,return=minimal")
            .json(page)
            .send().await.map_err(|e| format!("Envoi des statistiques appareil impossible : {e}"))?;
        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(format!("Supabase gl_device_game_stats HTTP {status} : {body}"));
        }
        snapshot_pages += page.len();
    }

    let current_stat_ids: std::collections::HashSet<String> =
        local_stats.iter().map(|stat| stat.game_id.clone()).collect();
    let stale_stat_ids: Vec<String> = existing_stat_keys.into_iter()
        .map(|row| row.game_id)
        .filter(|game_id| {
            !current_stat_ids.contains(game_id)
                && !active_game_ids.contains(game_id)
        })
        .collect();
    for stale_batch in stale_stat_ids.chunks(100) {
        if stale_batch.is_empty() { continue; }
        let values = stale_batch.iter()
            .map(|game_id| format!("\"{}\"", game_id.replace('\\', "\\\\").replace('"', "\\\"")))
            .collect::<Vec<_>>()
            .join(",");
        let filter = format!("in.({values})");
        let response = headers(client.delete(format!("{base}/rest/v1/gl_device_game_stats")))
            .query(&[
                ("device_id", format!("eq.{device_id}")),
                ("game_id", filter),
            ])
            .send().await.map_err(|e| format!("Nettoyage des anciens snapshots appareil impossible : {e}"))?;
        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(format!("Suppression des anciens snapshots HTTP {status} : {body}"));
        }
    }

    // Resolve public metadata for locally owned sessions only.
    let mut steam_metadata_cache =
        std::collections::HashMap::<String, (String, String, String, String, String)>::new();

    for item in &mut settings.tracked_sessions {
        item.device_id = device_id.clone();
        item.device_name = device_name.clone();
        if item.session_id.is_empty() {
            let game_hash = item.game_id.bytes().fold(0u64, |hash, byte| {
                hash.wrapping_mul(31).wrapping_add(byte as u64)
            });
            item.session_id = format!("{:016x}", item.started_at ^ game_hash);
        }
        if let Some(custom) = settings.custom_games.iter().find(|game| game.id == item.game_id) {
            if let Some(url) = custom.hero_url.as_deref() { item.hero_url = public_art_url(url); }
            if let Some(url) = custom.cover_url.as_deref() { item.cover_url = public_art_url(url); }
        }
        if let Some(hero) = settings.custom_heroes.get(&item.game_id) {
            let url = public_art_url(hero);
            if !url.is_empty() { item.hero_url = url; }
        }
        if let Some(cached_name) = settings.steam_app_name_cache.get(&item.game_id) {
            if item.game_name.trim().is_empty()
                || item.game_name.starts_with("AppID ")
                || item.game_name.starts_with("Jeu ") {
                item.game_name = cached_name.clone();
            }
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
            let needs_steam_name = item.game_name.trim().is_empty()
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
            let (hero, logo, cover, icon) = crate::steam_local::steam_cdn_urls(&item.game_id);
            if item.hero_url.is_empty() { item.hero_url = hero; }
            if item.logo_url.is_empty() { item.logo_url = logo; }
            if item.cover_url.is_empty() { item.cover_url = cover; }
            if item.icon_url.is_empty() { item.icon_url = icon; }
        }
    }

    // Upload only finalized local sessions. A retry is safe because session_id is stable.
    let payload: Vec<CloudSession> = settings.tracked_sessions.iter()
        .filter(|item| item.session_id.starts_with("gl_"))
        .filter(|item| item.duration_mins > 0 && !active_game_ids.contains(&item.game_id))
        .filter_map(|item| {
            let started = chrono::DateTime::<chrono::Utc>::from_timestamp(item.started_at as i64, 0)?;
            let duration = (item.duration_mins as i64).saturating_mul(60);
            let ended = started + chrono::Duration::seconds(duration);
            Some(CloudSession {
                user_id: user_id.clone(),
                session_id: item.session_id.clone(),
                device_id: device_id.clone(),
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
        })
        .collect();

    let mut uploaded_sessions = 0usize;
    for page in payload.chunks(250) {
        if page.is_empty() { continue; }
        let response = headers(client.post(format!(
            "{base}/rest/v1/gl_play_sessions?on_conflict=user_id,session_id"
        )))
            .header("Content-Type", "application/json")
            .header("Prefer", "resolution=merge-duplicates,return=minimal")
            .json(page)
            .send().await.map_err(|e| format!("Envoi des sessions impossibles : {e}"))?;
        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(format!("Supabase gl_play_sessions HTTP {status} : {body}"));
        }
        uploaded_sessions += page.len();
    }

    let devices_response = headers(client.get(format!(
        "{base}/rest/v1/gl_devices?select=device_id,device_name"
    )))
        .send().await.map_err(|e| format!("Lecture des appareils impossible : {e}"))?;
    if !devices_response.status().is_success() {
        let status = devices_response.status();
        let body = devices_response.text().await.unwrap_or_default();
        return Err(format!("Lecture gl_devices HTTP {status} : {body}"));
    }
    let devices: Vec<CloudDeviceRow> = devices_response.json().await
        .map_err(|e| format!("Réponse gl_devices invalide : {e}"))?;
    let device_names: std::collections::HashMap<String, String> =
        devices.into_iter().map(|device| (device.device_id, device.device_name)).collect();

    // Pull every cloud session into the remote cache. The current device's own
    // records remain sourced from tracked_sessions and are never overwritten by cloud.
    const PAGE_SIZE: usize = 1000;
    let mut remote_rows = Vec::<CloudSessionRow>::new();
    let mut offset = 0usize;
    loop {
        let url = format!(
            "{base}/rest/v1/gl_play_sessions?select=session_id,device_id,game_id,game_name,hero_url,logo_url,cover_url,icon_url,started_at,duration_seconds&order=started_at.desc,session_id.asc&limit={PAGE_SIZE}&offset={offset}"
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
        remote_rows.append(&mut page);
        if page_len < PAGE_SIZE { break; }
        offset = offset.saturating_add(page_len);
    }

    let mut imported = 0usize;
    let mut updated = 0usize;
    let mut remote_sessions = Vec::new();
    for row in remote_rows {
        // Old cloud rows were previously imported from Steam logs or legacy history.
        // Only Game Launcher watcher sessions participate in dated period statistics.
        if !row.session_id.starts_with("gl_") { continue; }
        let Ok(started) = chrono::DateTime::parse_from_rfc3339(&row.started_at) else { continue; };
        let started_at = started.timestamp().max(0) as u64;
        let local = started.with_timezone(&chrono::Local);
        let duration_mins =
            (row.duration_seconds.max(0) as u64 / 60).min(u32::MAX as u64) as u32;

        if row.device_id == device_id {
            // If this installation has no local copy (for example after restoring a
            // backup), restore its own row once. Thereafter the local record owns it.
            if !settings.tracked_sessions.iter().any(|session| session.session_id == row.session_id) {
                settings.tracked_sessions.push(crate::models::PlaySession {
                    session_id: row.session_id,
                    device_id: device_id.clone(),
                    device_name: device_name.clone(),
                    game_id: row.game_id,
                    game_name: row.game_name,
                    hero_url: row.hero_url,
                    logo_url: row.logo_url,
                    cover_url: row.cover_url,
                    icon_url: row.icon_url,
                    date: local.format("%Y-%m-%d").to_string(),
                    start_time: local.format("%H:%M").to_string(),
                    duration_mins,
                    started_at,
                });
                imported += 1;
            }
            continue;
        }

        let name = device_names.get(&row.device_id).cloned().unwrap_or_else(|| row.device_id.clone());
        let session = crate::models::PlaySession {
            session_id: row.session_id,
            device_id: row.device_id,
            device_name: name,
            game_id: row.game_id,
            game_name: row.game_name,
            hero_url: row.hero_url,
            logo_url: row.logo_url,
            cover_url: row.cover_url,
            icon_url: row.icon_url,
            date: local.format("%Y-%m-%d").to_string(),
            start_time: local.format("%H:%M").to_string(),
            duration_mins,
            started_at,
        };
        if let Some(existing) = settings.synced_sessions.iter()
            .find(|current| current.session_id == session.session_id) {
            if existing.duration_mins != session.duration_mins
                || existing.device_id != session.device_id
                || existing.game_name != session.game_name
                || existing.started_at != session.started_at
                || existing.date != session.date
                || existing.device_name != session.device_name {
                updated += 1;
            }
        } else {
            imported += 1;
        }
        remote_sessions.push(session);
    }
    // Pull other devices' cumulative snapshots separately from their dated sessions.
    let mut remote_stats = Vec::<CloudDeviceGameStatRow>::new();
    let mut stats_offset = 0usize;
    loop {
        let url = format!(
            "{base}/rest/v1/gl_device_game_stats?select=device_id,game_id,game_name,source,playtime_minutes,playtime_2weeks_minutes,last_played,hero_url,logo_url,cover_url,icon_url,captured_at&order=device_id.asc,game_id.asc&limit={PAGE_SIZE}&offset={stats_offset}"
        );
        let response = headers(client.get(url))
            .send().await.map_err(|e| format!("Lecture des statistiques appareil impossible : {e}"))?;
        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(format!("Supabase gl_device_game_stats HTTP {status} : {body}"));
        }
        let mut page: Vec<CloudDeviceGameStatRow> = response.json().await
            .map_err(|e| format!("Réponse gl_device_game_stats invalide : {e}"))?;
        let page_len = page.len();
        remote_stats.append(&mut page);
        if page_len < PAGE_SIZE { break; }
        stats_offset = stats_offset.saturating_add(page_len);
    }
    settings.synced_game_stats = remote_stats.into_iter()
        .filter(|stat| stat.device_id != device_id)
        .map(|stat| crate::models::DeviceGameStat {
            device_id: stat.device_id.clone(),
            device_name: device_names.get(&stat.device_id).cloned().unwrap_or(stat.device_id),
            game_id: stat.game_id,
            game_name: stat.game_name,
            source: stat.source,
            playtime_minutes: stat.playtime_minutes,
            playtime_2weeks_minutes: stat.playtime_2weeks_minutes,
            last_played: stat.last_played,
            hero_url: stat.hero_url,
            logo_url: stat.logo_url,
            cover_url: stat.cover_url,
            icon_url: stat.icon_url,
            captured_at: stat.captured_at,
        })
        .collect();

    // The watcher may have recorded another minute while the network requests
    // were in flight. Reload the latest local settings and merge only cloud caches
    // plus metadata/session changes from our initial sync snapshot.
    let mut latest_settings = crate::storage::load_settings(&app);
    for synced_local in &settings.tracked_sessions {
        let existing_index = latest_settings.tracked_sessions.iter().position(|current| {
            (!synced_local.session_id.is_empty() && current.session_id == synced_local.session_id)
                || (current.device_id == device_id
                    && current.game_id == synced_local.game_id
                    && current.started_at == synced_local.started_at)
        });

        if let Some(index) = existing_index {
            let existing = &mut latest_settings.tracked_sessions[index];
            if synced_local.duration_mins > existing.duration_mins {
                let delta = synced_local.duration_mins - existing.duration_mins;
                existing.duration_mins = synced_local.duration_mins;
                let days = latest_settings.game_daily_playtime
                    .entry(synced_local.game_id.clone()).or_default();
                let minutes = days.entry(synced_local.date.clone()).or_insert(0);
                *minutes = minutes.saturating_add(delta);
            }
            if existing.session_id.is_empty() {
                existing.session_id = synced_local.session_id.clone();
            }
            if existing.device_id.is_empty() {
                existing.device_id = device_id.clone();
            }
            if existing.device_name.is_empty() {
                existing.device_name = device_name.clone();
            }
            if existing.game_name.is_empty() || existing.game_name.starts_with("AppID ") {
                existing.game_name = synced_local.game_name.clone();
            }
            if existing.hero_url.is_empty() { existing.hero_url = synced_local.hero_url.clone(); }
            if existing.logo_url.is_empty() { existing.logo_url = synced_local.logo_url.clone(); }
            if existing.cover_url.is_empty() { existing.cover_url = synced_local.cover_url.clone(); }
            if existing.icon_url.is_empty() { existing.icon_url = synced_local.icon_url.clone(); }
        } else {
            // Recover a local row if a concurrent settings write removed it.
            let previous_session_minutes: u64 = latest_settings.tracked_sessions.iter()
                .filter(|current| current.game_id == synced_local.game_id
                    && current.date == synced_local.date)
                .map(|current| current.duration_mins as u64)
                .sum();
            let daily = latest_settings.game_daily_playtime
                .entry(synced_local.game_id.clone()).or_default();
            let daily_minutes = daily.entry(synced_local.date.clone()).or_insert(0);
            let required_total = previous_session_minutes
                .saturating_add(synced_local.duration_mins as u64);
            if required_total > *daily_minutes as u64 {
                *daily_minutes = required_total.min(u32::MAX as u64) as u32;
            }
            latest_settings.tracked_sessions.push(synced_local.clone());
        }
    }

    // The complete pull is authoritative for remote devices: replace this cache
    // instead of retaining rows deleted remotely during a previous session.
    latest_settings.synced_sessions = remote_sessions;
    latest_settings.synced_game_stats = settings.synced_game_stats;
    crate::storage::save_settings_to_disk(&app, &latest_settings)?;
    let _ = app.emit("playtime-updated", ());
    let _published = snapshot_pages + uploaded_sessions;
    Ok(imported + updated)
}

#[tauri::command]
pub async fn game_launcher_sync_now(app: tauri::AppHandle) -> Result<String, String> {
    let imported = sync_play_sessions(app).await?;
    Ok(format!(
        "Synchronisation terminée : données locales publiées, {imported} session(s) distante(s) ajoutée(s) ou actualisée(s)."
    ))
}

#[tauri::command]
pub async fn game_launcher_reset_cloud_playtime_data(app: tauri::AppHandle) -> Result<String, String> {
    let (base, key) = config(&app)?;
    let (token, user_id) = ensure_valid_session(&app).await?;
    let client = reqwest::Client::new();
    for table in ["gl_play_sessions", "gl_device_game_stats", "gl_devices"] {
        let response = client.delete(format!("{base}/rest/v1/{table}?user_id=eq.{user_id}"))
            .header("apikey", &key).bearer_auth(&token).send().await
            .map_err(|e| format!("Suppression cloud impossible : {e}"))?;
        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(format!("Supabase {table} HTTP {status} : {body}"));
        }
    }
    let mut settings = crate::storage::load_settings(&app);
    settings.synced_sessions.clear();
    settings.synced_game_stats.clear();
    crate::storage::save_settings_to_disk(&app, &settings)?;
    let _ = app.emit("playtime-updated", ());
    Ok("Historique cloud, snapshots et appareils synchronisés supprimés pour ce compte.".into())
}
