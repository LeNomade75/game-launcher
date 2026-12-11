use keyring::{Entry, Error as KeyringError};
use reqwest::Client;
use std::collections::HashMap;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::Mutex;

const KEYRING_SERVICE: &str = "com.gamelauncher.igdb";
const CLIENT_ID_ACCOUNT: &str = "twitch-client-id";
const CLIENT_SECRET_ACCOUNT: &str = "twitch-client-secret";
const TOKEN_URL: &str = "https://id.twitch.tv/oauth2/token";
const GAMES_URL: &str = "https://api.igdb.com/v4/games";
const LOGOS_URL: &str = "https://api.igdb.com/v4/logos";
const MAX_RESULTS: usize = 12;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IgdbStatus {
    pub configured: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IgdbGame {
    pub id: u64,
    pub name: String,
    pub slug: Option<String>,
    pub summary: Option<String>,
    pub first_release_date: Option<u64>,
    pub cover_url: Option<String>,
    pub logo_url: Option<String>,
    pub artwork_urls: Vec<String>,
    pub genres: Vec<String>,
    pub platforms: Vec<String>,
    pub developers: Vec<String>,
    pub publishers: Vec<String>,
    pub url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TwitchTokenResponse {
    access_token: String,
    expires_in: u64,
}

#[derive(Debug, Deserialize)]
struct IgdbImage {
    image_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct IgdbApiLogo {
    game: u64,
    url: Option<String>,
    alpha_channel: Option<bool>,
    width: Option<u32>,
    height: Option<u32>,
}

fn normalized_igdb_logo_url(raw_url: &str) -> Option<String> {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() {
        return None;
    }
    let https_url = if let Some(path) = trimmed.strip_prefix("//") {
        format!("https://{path}")
    } else if let Some(path) = trimmed.strip_prefix("http://") {
        format!("https://{path}")
    } else {
        trimmed.to_string()
    };
    if !https_url.starts_with("https://images.igdb.com/") {
        return None;
    }
    // IGDB returns the small thumbnail URL; request its dedicated logo size
    // while preserving the original extension (including transparent PNGs).
    Some(https_url.replacen("/t_thumb/", "/t_logo_med/", 1))
}

#[derive(Debug, Deserialize)]
struct IgdbNamedItem {
    name: String,
}

#[derive(Debug, Deserialize)]
struct IgdbCompany {
    name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct IgdbInvolvedCompany {
    developer: Option<bool>,
    publisher: Option<bool>,
    company: Option<IgdbCompany>,
}

#[derive(Debug, Deserialize)]
struct IgdbApiGame {
    id: u64,
    name: String,
    slug: Option<String>,
    summary: Option<String>,
    first_release_date: Option<u64>,
    cover: Option<IgdbImage>,
    artworks: Option<Vec<IgdbImage>>,
    screenshots: Option<Vec<IgdbImage>>,
    genres: Option<Vec<IgdbNamedItem>>,
    platforms: Option<Vec<IgdbNamedItem>>,
    involved_companies: Option<Vec<IgdbInvolvedCompany>>,
}

#[derive(Clone)]
struct CachedToken {
    value: String,
    expires_at: u64,
}

static TOKEN_CACHE: OnceLock<Mutex<Option<CachedToken>>> = OnceLock::new();

fn token_cache() -> &'static Mutex<Option<CachedToken>> {
    TOKEN_CACHE.get_or_init(|| Mutex::new(None))
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

fn credential_entry(account: &str) -> Result<Entry, String> {
    Entry::new(KEYRING_SERVICE, account)
        .map_err(|error| format!("Coffre sécurisé indisponible : {error}"))
}

fn read_credential(account: &str) -> Result<Option<String>, String> {
    match credential_entry(account)?.get_password() {
        Ok(value) if !value.trim().is_empty() => Ok(Some(value)),
        Ok(_) | Err(KeyringError::NoEntry) => Ok(None),
        Err(error) => Err(format!("Lecture du coffre sécurisé impossible : {error}")),
    }
}

fn save_credential(account: &str, value: &str) -> Result<(), String> {
    credential_entry(account)?
        .set_password(value)
        .map_err(|error| format!("Enregistrement dans le coffre sécurisé impossible : {error}"))
}

fn delete_credential(account: &str) -> Result<(), String> {
    match credential_entry(account)?.delete_credential() {
        Ok(()) | Err(KeyringError::NoEntry) => Ok(()),
        Err(error) => Err(format!("Suppression du coffre sécurisé impossible : {error}")),
    }
}

fn credentials() -> Result<(String, String), String> {
    let client_id = read_credential(CLIENT_ID_ACCOUNT)?
        .ok_or_else(|| "IGDB n'est pas configuré. Ajoutez votre Twitch Client ID et Client Secret dans Paramètres > Jeux locaux.".to_string())?;
    let client_secret = read_credential(CLIENT_SECRET_ACCOUNT)?
        .ok_or_else(|| "IGDB n'est pas configuré. Ajoutez votre Twitch Client ID et Client Secret dans Paramètres > Jeux locaux.".to_string())?;
    Ok((client_id, client_secret))
}

fn http_client() -> Result<Client, String> {
    Client::builder()
        .timeout(Duration::from_secs(20))
        .user_agent(concat!("GameLauncher/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|error| format!("Client HTTP indisponible : {error}"))
}

async fn request_access_token(client_id: &str, client_secret: &str) -> Result<CachedToken, String> {
    let response = http_client()?
        .post(TOKEN_URL)
        .query(&[
            ("client_id", client_id),
            ("client_secret", client_secret),
            ("grant_type", "client_credentials"),
        ])
        .send()
        .await
        .map_err(|error| format!("Connexion à Twitch impossible : {error}"))?;

    let status = response.status();
    if !status.is_success() {
        let detail = response.text().await.unwrap_or_default();
        let detail = detail.chars().take(240).collect::<String>();
        return Err(format!("Authentification Twitch refusée (HTTP {status}). {detail}"));
    }

    let token: TwitchTokenResponse = response
        .json()
        .await
        .map_err(|error| format!("Réponse OAuth Twitch invalide : {error}"))?;

    Ok(CachedToken {
        value: token.access_token,
        expires_at: now_unix().saturating_add(token.expires_in),
    })
}

fn restore_credential(account: &str, previous: Option<&str>) -> Result<(), String> {
    match previous {
        Some(value) => save_credential(account, value),
        None => delete_credential(account),
    }
}

async fn access_token() -> Result<(String, String), String> {
    let (client_id, client_secret) = credentials()?;
    {
        let cache = token_cache().lock().await;
        if let Some(cached) = cache.as_ref() {
            if cached.expires_at > now_unix().saturating_add(60) {
                return Ok((client_id, cached.value.clone()));
            }
        }
    }

    let token = request_access_token(&client_id, &client_secret).await?;
    let value = token.value.clone();
    *token_cache().lock().await = Some(token);
    Ok((client_id, value))
}

fn image_url(image_id: &str, size: &str) -> String {
    format!("https://images.igdb.com/igdb/image/upload/t_{size}/{image_id}.jpg")
}

fn unique_names(items: Option<Vec<IgdbNamedItem>>) -> Vec<String> {
    let mut names = items
        .unwrap_or_default()
        .into_iter()
        .map(|item| item.name.trim().to_string())
        .filter(|name| !name.is_empty())
        .collect::<Vec<_>>();
    names.sort();
    names.dedup();
    names
}

fn map_game(game: IgdbApiGame, logo_url: Option<String>) -> IgdbGame {
    let cover_url = game.cover
        .and_then(|cover| cover.image_id)
        .map(|image_id| image_url(&image_id, "cover_big"));

    let mut artwork_urls = game.artworks
        .unwrap_or_default()
        .into_iter()
        .filter_map(|artwork| artwork.image_id)
        .map(|image_id| image_url(&image_id, "1080p"))
        .collect::<Vec<_>>();

    if artwork_urls.is_empty() {
        artwork_urls = game.screenshots
            .unwrap_or_default()
            .into_iter()
            .filter_map(|screenshot| screenshot.image_id)
            .map(|image_id| image_url(&image_id, "screenshot_huge"))
            .collect();
    }
    artwork_urls.dedup();
    let mut developers = Vec::new();
    let mut publishers = Vec::new();
    for involved in game.involved_companies.unwrap_or_default() {
        let Some(name) = involved.company.and_then(|company| company.name) else {
            continue;
        };
        if involved.developer.unwrap_or(false) {
            developers.push(name.clone());
        }
        if involved.publisher.unwrap_or(false) {
            publishers.push(name);
        }
    }
    developers.sort();
    developers.dedup();
    publishers.sort();
    publishers.dedup();

    let url = game.slug.as_ref().map(|slug| format!("https://www.igdb.com/games/{slug}"));
    IgdbGame {
        id: game.id,
        name: game.name,
        slug: game.slug,
        summary: game.summary,
        first_release_date: game.first_release_date,
        cover_url,
        logo_url,
        artwork_urls,
        genres: unique_names(game.genres),
        platforms: unique_names(game.platforms),
        developers,
        publishers,
        url,
    }
}

#[tauri::command]
pub fn get_igdb_status() -> Result<IgdbStatus, String> {
    let client_id = read_credential(CLIENT_ID_ACCOUNT)?;
    let client_secret = read_credential(CLIENT_SECRET_ACCOUNT)?;
    Ok(IgdbStatus {
        configured: client_id.is_some() && client_secret.is_some(),
    })
}

#[tauri::command]
pub async fn set_igdb_credentials(client_id: String, client_secret: String) -> Result<IgdbStatus, String> {
    let client_id = client_id.trim().to_string();
    let client_secret = client_secret.trim().to_string();
    if client_id.is_empty() || client_secret.is_empty() {
        return Err("Le Client ID et le Client Secret Twitch sont requis.".to_string());
    }
    if client_id.len() > 200 || client_secret.len() > 500 {
        return Err("Les identifiants Twitch sont trop longs.".to_string());
    }

    // Validate the new pair first. Existing valid credentials remain untouched
    // when the user enters a typo or Twitch temporarily rejects the request.
    let validated_token = request_access_token(&client_id, &client_secret).await?;
    let previous_client_id = read_credential(CLIENT_ID_ACCOUNT)?;
    let previous_client_secret = read_credential(CLIENT_SECRET_ACCOUNT)?;

    save_credential(CLIENT_ID_ACCOUNT, &client_id)?;
    if let Err(error) = save_credential(CLIENT_SECRET_ACCOUNT, &client_secret) {
        let restore_id = restore_credential(CLIENT_ID_ACCOUNT, previous_client_id.as_deref());
        let restore_secret = restore_credential(CLIENT_SECRET_ACCOUNT, previous_client_secret.as_deref());
        if restore_id.is_err() || restore_secret.is_err() {
            return Err(format!(
                "{error} Les anciens identifiants n'ont pas pu être entièrement restaurés."
            ));
        }
        return Err(error);
    }

    *token_cache().lock().await = Some(validated_token);
    Ok(IgdbStatus { configured: true })
}

#[tauri::command]
pub async fn clear_igdb_credentials() -> Result<IgdbStatus, String> {
    delete_credential(CLIENT_ID_ACCOUNT)?;
    delete_credential(CLIENT_SECRET_ACCOUNT)?;
    *token_cache().lock().await = None;
    Ok(IgdbStatus { configured: false })
}

#[tauri::command]
pub async fn test_igdb_connection() -> Result<String, String> {
    let _ = access_token().await?;
    Ok("Connexion IGDB réussie.".to_string())
}

#[tauri::command]
pub async fn search_igdb_games(query: String) -> Result<Vec<IgdbGame>, String> {
    let query = query
        .chars()
        .filter(|character| !character.is_control() && *character != '"' && *character != '\\' && *character != ';')
        .collect::<String>()
        .trim()
        .to_string();
    if query.is_empty() {
        return Err("Saisissez le nom d'un jeu à rechercher.".to_string());
    }
    if query.len() > 120 {
        return Err("La recherche est limitée à 120 caractères.".to_string());
    }

    let (client_id, token) = access_token().await?;
    let body = format!(
        "search \"{}\"; fields id,name,slug,summary,first_release_date,cover.image_id,artworks.image_id,screenshots.image_id,genres.name,platforms.name,involved_companies.company.name,involved_companies.developer,involved_companies.publisher; limit {};",
        query,
        MAX_RESULTS
    );

    let response = http_client()?
        .post(GAMES_URL)
        .header("Client-ID", client_id)
        .bearer_auth(token)
        .header("Accept", "application/json")
        .body(body)
        .send()
        .await
        .map_err(|error| format!("Recherche IGDB impossible : {error}"))?;

    let status = response.status();
    if !status.is_success() {
        let detail = response.text().await.unwrap_or_default();
        let detail = detail.chars().take(240).collect::<String>();
        return Err(format!("IGDB a refusé la recherche (HTTP {status}). {detail}"));
    }

    let games: Vec<IgdbApiGame> = response
        .json()
        .await
        .map_err(|error| format!("Réponse IGDB invalide : {error}"))?;

    // Game logos live on IGDB's dedicated /logos endpoint rather than the
    // games record. Fetch all matching IDs in one request to avoid N+1 calls.
    let logo_urls_by_game = if games.is_empty() {
        HashMap::new()
    } else {
        let game_ids = games.iter().map(|game| game.id.to_string()).collect::<Vec<_>>().join(",");
        let logo_body = format!(
            "fields game,url,alpha_channel,width,height; where game = ({game_ids}); limit 200;"
        );
        let logo_response = http_client()
            .and_then(|client| {
                // Keep the authenticated batched request in the same async flow.
                Ok(client)
            });
        let mut selected = HashMap::<u64, (bool, u32, u32, String)>::new();
        if let Ok(client) = logo_response {
            if let Ok(response) = client
                .post(LOGOS_URL)
                .header("Client-ID", &client_id)
                .bearer_auth(&token)
                .header("Accept", "application/json")
                .body(logo_body)
                .send()
                .await
            {
                if response.status().is_success() {
                    if let Ok(logos) = response.json::<Vec<IgdbApiLogo>>().await {
                        for logo in logos {
                            let Some(url) = logo.url.as_deref().and_then(normalized_igdb_logo_url) else {
                                continue;
                            };
                            let candidate = (
                                logo.alpha_channel.unwrap_or(false),
                                logo.width.unwrap_or(0),
                                logo.height.unwrap_or(0),
                                url,
                            );
                            let replace = selected.get(&logo.game)
                                .map(|current| {
                                    (candidate.0, candidate.1, candidate.2)
                                        > (current.0, current.1, current.2)
                                })
                                .unwrap_or(true);
                            if replace {
                                selected.insert(logo.game, candidate);
                            }
                        }
                    }
                }
            }
        }
        selected.into_iter().map(|(game_id, (_, _, _, url))| (game_id, url)).collect()
    };

    Ok(games
        .into_iter()
        .map(|game| {
            let logo_url = logo_urls_by_game.get(&game.id).cloned();
            map_game(game, logo_url)
        })
        .collect())
}
