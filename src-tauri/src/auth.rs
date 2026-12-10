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
    user: Option<AuthUser>,
    msg: Option<String>,
    message: Option<String>,
    error_description: Option<String>,
    error: Option<String>,
}

struct AuthSession {
    access_token: String,
    email: Option<String>,
    user_id: Option<String>,
}

static SESSION: OnceLock<Mutex<Option<AuthSession>>> = OnceLock::new();

fn session() -> &'static Mutex<Option<AuthSession>> {
    SESSION.get_or_init(|| Mutex::new(None))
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
        access_token: None, user: None, msg: None, message: None,
        error_description: None, error: None,
    });
    if !status.is_success() {
        return Err(parse_error(status, &body));
    }
    if let (Some(token), Some(user)) = (body.access_token, body.user) {
        *session().lock().map_err(|_| "Session indisponible".to_string())? =
            Some(AuthSession { access_token: token, email: user.email, user_id: Some(user.id) });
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
        access_token: None, user: None, msg: None, message: None,
        error_description: None, error: None,
    });
    if !status.is_success() {
        return Err(parse_error(status, &body));
    }
    let token = body.access_token.ok_or_else(|| "Supabase n'a pas retourné de jeton de session.".to_string())?;
    let user = body.user.ok_or_else(|| "Supabase n'a pas retourné le profil utilisateur.".to_string())?;
    let result = AuthStatus { authenticated: true, email: user.email.clone(), user_id: Some(user.id.clone()) };
    *session().lock().map_err(|_| "Session indisponible".to_string())? =
        Some(AuthSession { access_token: token, email: user.email, user_id: Some(user.id) });
    Ok(result)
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
                .post(format!("{base}/auth/v1/logout"))
                .header("apikey", key)
                .bearer_auth(current.access_token)
                .send().await;
        }
    }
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
