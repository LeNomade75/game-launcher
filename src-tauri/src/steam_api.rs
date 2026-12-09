use crate::models::{
    GameAchievementsSummary, GameDetails, SteamAchievementItem, SteamProfile, SteamSocialData,
};
use crate::steam_local::{
    detect_active_steam_account, detect_steam_path, local_avatar_path, read_local_friends,
};

fn extract_xml_tag(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = xml.find(&open)? + open.len();
    let rest = &xml[start..];
    let end = rest.find(&close)?;
    let inner = rest[..end].trim();

    let clean = if let Some(stripped) = inner
        .strip_prefix("<![CDATA[")
        .and_then(|s| s.strip_suffix("]]>"))
    {
        stripped.trim()
    } else {
        inner
    };

    if clean.is_empty() {
        None
    } else {
        Some(
            clean
                .replace("&amp;", "&")
                .replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&quot;", "\"")
                .replace("&#39;", "'"),
        )
    }
}

async fn fetch_public_profile_xml(client: &reqwest::Client, steam_id: &str) -> Option<SteamProfile> {
    let url = format!("https://steamcommunity.com/profiles/{steam_id}/?xml=1");
    let resp = client.get(&url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let xml = resp.text().await.ok()?;

    // Private or non-existent profile may omit <steamID>
    let persona_name = extract_xml_tag(&xml, "steamID")?;
    let avatar_url = extract_xml_tag(&xml, "avatarFull").unwrap_or_default();
    let online_state = extract_xml_tag(&xml, "onlineState")
        .unwrap_or_default()
        .to_ascii_lowercase();

    let game_extra_info = extract_xml_tag(&xml, "inGameInfo")
        .and_then(|block| extract_xml_tag(&block, "gameName"));

    let persona_state = match online_state.as_str() {
        "in-game" => 1,
        "online" => 1,
        _ => {
            if game_extra_info.is_some() {
                1
            } else {
                0
            }
        }
    };

    Some(SteamProfile {
        steam_id: steam_id.to_string(),
        persona_name,
        avatar_url,
        persona_state,
        game_extra_info,
        game_id: None,
    })
}

pub async fn fetch_auto_steam_social() -> Option<SteamSocialData> {
    let steam_path = detect_steam_path()?;
    let account = detect_active_steam_account()?;

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(6))
        .user_agent("SteamLauncher/1.0")
        .build()
        .ok()?;

    let local_user_avatar = local_avatar_path(&steam_path, &account.steam_id).unwrap_or_default();

    let profile = match fetch_public_profile_xml(&client, &account.steam_id).await {
        Some(mut p) => {
            if p.avatar_url.is_empty() {
                p.avatar_url = local_user_avatar;
            }
            p
        }
        None => SteamProfile {
            steam_id: account.steam_id.clone(),
            persona_name: account.persona_name.clone(),
            avatar_url: local_user_avatar,
            persona_state: 1,
            game_extra_info: None,
            game_id: None,
        },
    };

    let local_friends = read_local_friends(&steam_path, account.account_id);
    let total_friends = local_friends.len();

    let mut tasks = Vec::new();
    for friend in local_friends.into_iter().take(24) {
        let client_ref = client.clone();
        let fallback_avatar = if !friend.avatar_hash.is_empty()
            && friend.avatar_hash != "0000000000000000000000000000000000000000"
        {
            format!(
                "https://avatars.steamstatic.com/{}_full.jpg",
                friend.avatar_hash
            )
        } else {
            local_avatar_path(&steam_path, &friend.steam_id).unwrap_or_default()
        };

        tasks.push(tauri::async_runtime::spawn(async move {
            match fetch_public_profile_xml(&client_ref, &friend.steam_id).await {
                Some(mut p) => {
                    if p.avatar_url.is_empty() {
                        p.avatar_url = fallback_avatar;
                    }
                    p
                }
                None => SteamProfile {
                    steam_id: friend.steam_id,
                    persona_name: friend.persona_name,
                    avatar_url: fallback_avatar,
                    persona_state: 0,
                    game_extra_info: None,
                    game_id: None,
                },
            }
        }));
    }

    let mut all_friends = Vec::new();
    for task in tasks {
        if let Ok(p) = task.await {
            all_friends.push(p);
        }
    }

    all_friends.sort_by(|a, b| {
        let a_ingame = a.game_extra_info.is_some();
        let b_ingame = b.game_extra_info.is_some();
        b_ingame
            .cmp(&a_ingame)
            .then_with(|| (b.persona_state > 0).cmp(&(a.persona_state > 0)))
            .then_with(|| {
                a.persona_name
                    .to_ascii_lowercase()
                    .cmp(&b.persona_name.to_ascii_lowercase())
            })
    });

    let online_friends: Vec<SteamProfile> = all_friends
        .iter()
        .filter(|f| f.persona_state > 0 || f.game_extra_info.is_some())
        .cloned()
        .collect();

    let friends = if !online_friends.is_empty() {
        online_friends
    } else {
        all_friends.iter().take(8).cloned().collect()
    };

    Some(SteamSocialData {
        profile,
        friends,
        all_friends,
        total_friends,
    })
}

pub async fn fetch_hd_backdrop(appid: &str) -> Option<String> {
    let url = format!(
        "https://store.steampowered.com/api/appdetails?appids={}&filters=screenshots,background",
        appid.trim()
    );

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(8))
        .build()
        .ok()?;

    let resp = client.get(&url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }

    let json: serde_json::Value = resp.json().await.ok()?;
    let entry = json.get(appid.trim())?;
    if !entry.get("success").and_then(|v| v.as_bool()).unwrap_or(false) {
        return None;
    }

    let data = entry.get("data")?;
    if let Some(screenshots) = data.get("screenshots").and_then(|v| v.as_array()) {
        for shot in screenshots {
            if let Some(full) = shot.get("path_full").and_then(|v| v.as_str()) {
                let clean = full.trim();
                if !clean.is_empty() {
                    return Some(clean.to_string());
                }
            }
        }
    }

    data.get("background_raw")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn decode_html_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
}

/// Maps a Kuro UI language code to the Steam Web API `l=` value.
pub fn steam_lang_code(lang: &str) -> &'static str {
    match lang.trim().to_ascii_lowercase().as_str() {
        "fr" => "french",
        "es" => "spanish",
        "de" => "german",
        "pl" => "polish",
        _ => "english",
    }
}

async fn fetch_store_appdetails_entry(
    client: &reqwest::Client,
    id: &str,
    steam_lang: Option<&str>,
) -> Option<serde_json::Value> {
    let url = if let Some(l) = steam_lang {
        format!("https://store.steampowered.com/api/appdetails?appids={id}&l={l}")
    } else {
        format!("https://store.steampowered.com/api/appdetails?appids={id}")
    };
    let resp = client.get(&url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let json: serde_json::Value = resp.json().await.ok()?;
    let entry = json.get(id)?;
    if !entry.get("success").and_then(|v| v.as_bool()).unwrap_or(false) {
        return None;
    }
    entry.get("data").cloned()
}

pub async fn fetch_game_details(appid: &str, lang: &str) -> Option<GameDetails> {
    let id = appid.trim();
    if id.is_empty() {
        return None;
    }

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(8))
        .user_agent("SteamLauncher/1.0")
        .build()
        .ok()?;

    let data = match fetch_store_appdetails_entry(&client, id, Some(steam_lang_code(lang))).await {
        Some(d) => d,
        None => fetch_store_appdetails_entry(&client, id, None).await?,
    };

    let short_description = data
        .get("short_description")
        .and_then(|v| v.as_str())
        .map(|s| decode_html_entities(s.trim()))
        .unwrap_or_default();

    let developers = data
        .get("developers")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(|s| s.trim().to_string()))
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();

    let publishers = data
        .get("publishers")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(|s| s.trim().to_string()))
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();

    let release_date = data
        .get("release_date")
        .and_then(|v| v.get("date"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .unwrap_or_default();

    let genres = data
        .get("genres")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.get("description").and_then(|d| d.as_str()))
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();

    let metacritic_score = data
        .get("metacritic")
        .and_then(|v| v.get("score"))
        .and_then(|v| v.as_u64())
        .map(|n| n as u32);

    let screenshots = data
        .get("screenshots")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.get("path_full").and_then(|p| p.as_str()))
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .take(8)
                .collect()
        })
        .unwrap_or_default();

    let header_image = data
        .get("header_image")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .unwrap_or_default();

    Some(GameDetails {
        appid: id.to_string(),
        short_description,
        developers,
        publishers,
        release_date,
        genres,
        metacritic_score,
        screenshots,
        header_image,
    })
}

pub fn parse_steam_achievements_xml(appid: &str, xml: &str) -> Option<GameAchievementsSummary> {
    let mut achievements = Vec::new();
    let mut rest = xml;

    while let Some(start_idx) = rest.find("<achievement") {
        let after_open = &rest[start_idx..];
        let Some(tag_end) = after_open.find('>') else {
            break;
        };
        let open_tag = &after_open[..tag_end];
        let unlocked = open_tag.contains("closed=\"1\"");

        let body_and_tail = &after_open[tag_end + 1..];
        let Some(close_idx) = body_and_tail.find("</achievement>") else {
            break;
        };
        let block = &body_and_tail[..close_idx];

        let api_name = extract_xml_tag(block, "apiname").unwrap_or_default();
        let name = extract_xml_tag(block, "name").unwrap_or_else(|| api_name.clone());
        let description = extract_xml_tag(block, "description").unwrap_or_default();
        let icon_closed = extract_xml_tag(block, "iconClosed");
        let icon_open = extract_xml_tag(block, "iconOpen");
        let icon_url = if unlocked {
            icon_closed.or(icon_open).unwrap_or_default()
        } else {
            icon_open.or(icon_closed).unwrap_or_default()
        };
        let unlock_time = extract_xml_tag(block, "unlockTimestamp")
            .and_then(|s| s.trim().parse::<u64>().ok())
            .filter(|&t| t > 0);

        if !name.is_empty() {
            achievements.push(SteamAchievementItem {
                api_name,
                name,
                description,
                icon_url,
                unlocked,
                unlock_time,
            });
        }

        rest = &body_and_tail[close_idx + "</achievement>".len()..];
    }

    if achievements.is_empty() {
        return None;
    }

    achievements.sort_by(|a, b| {
        b.unlocked
            .cmp(&a.unlocked)
            .then_with(|| b.unlock_time.unwrap_or(0).cmp(&a.unlock_time.unwrap_or(0)))
            .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
    });

    let total = achievements.len();
    let unlocked = achievements.iter().filter(|a| a.unlocked).count();
    let percent = ((unlocked * 100) / total) as u32;

    Some(GameAchievementsSummary {
        appid: appid.to_string(),
        total,
        unlocked,
        percent,
        achievements,
        source: "steamcommunity".to_string(),
    })
}

async fn fetch_achievements_web_api(
    client: &reqwest::Client,
    steam_id: &str,
    appid: &str,
    api_key: &str,
    steam_lang: &str,
) -> Option<GameAchievementsSummary> {
    let player_url = format!(
        "https://api.steampowered.com/ISteamUserStats/GetPlayerAchievements/v1/?key={api_key}&steamid={steam_id}&appid={appid}&l={steam_lang}"
    );
    let schema_url = format!(
        "https://api.steampowered.com/ISteamUserStats/GetSchemaForGame/v2/?key={api_key}&appid={appid}&l={steam_lang}"
    );

    let p_resp = client.get(&player_url).send().await;
    let s_resp = client.get(&schema_url).send().await;
    let p_json: serde_json::Value = p_resp.ok()?.json().await.ok()?;
    let player_list = p_json
        .get("playerstats")
        .and_then(|ps| ps.get("achievements"))
        .and_then(|a| a.as_array())?;

    let mut schema_map = std::collections::HashMap::<String, serde_json::Value>::new();
    if let Ok(sr) = s_resp {
        if let Ok(s_json) = sr.json::<serde_json::Value>().await {
            if let Some(arr) = s_json
                .get("game")
                .and_then(|g| g.get("availableGameStats"))
                .and_then(|ags| ags.get("achievements"))
                .and_then(|a| a.as_array())
            {
                for item in arr {
                    if let Some(name) = item.get("name").and_then(|v| v.as_str()) {
                        schema_map.insert(name.to_string(), item.clone());
                    }
                }
            }
        }
    }

    let mut achievements = Vec::new();
    for entry in player_list {
        let api_name = entry
            .get("apiname")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if api_name.is_empty() {
            continue;
        }
        let unlocked = entry.get("achieved").and_then(|v| v.as_u64()).unwrap_or(0) == 1;
        let unlock_time = entry
            .get("unlocktime")
            .and_then(|v| v.as_u64())
            .filter(|&t| t > 0);
        let schema = schema_map.get(&api_name);
        let name = schema
            .and_then(|s| s.get("displayName"))
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&api_name)
            .to_string();
        let description = schema
            .and_then(|s| s.get("description"))
            .and_then(|v| v.as_str())
            .map(str::trim)
            .unwrap_or("")
            .to_string();
        let icon_url = if unlocked {
            schema.and_then(|s| s.get("icon")).and_then(|v| v.as_str())
        } else {
            schema
                .and_then(|s| s.get("icongray"))
                .and_then(|v| v.as_str())
                .or_else(|| schema.and_then(|s| s.get("icon")).and_then(|v| v.as_str()))
        }
        .unwrap_or("")
        .to_string();

        achievements.push(SteamAchievementItem {
            api_name,
            name,
            description,
            icon_url,
            unlocked,
            unlock_time,
        });
    }

    if achievements.is_empty() {
        return None;
    }

    achievements.sort_by(|a, b| {
        b.unlocked
            .cmp(&a.unlocked)
            .then_with(|| b.unlock_time.unwrap_or(0).cmp(&a.unlock_time.unwrap_or(0)))
            .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
    });

    let total = achievements.len();
    let unlocked = achievements.iter().filter(|a| a.unlocked).count();
    let percent = ((unlocked * 100) / total) as u32;

    Some(GameAchievementsSummary {
        appid: appid.to_string(),
        total,
        unlocked,
        percent,
        achievements,
        source: "steam_api".to_string(),
    })
}

pub async fn fetch_game_achievements(
    appid: &str,
    api_key: &str,
    lang: &str,
) -> Option<GameAchievementsSummary> {
    let steam_lang = steam_lang_code(lang);
    let id = appid.trim();
    if id.is_empty() {
        return None;
    }
    let account = detect_active_steam_account()?;

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(8))
        .user_agent("SteamLauncher/1.0")
        .build()
        .ok()?;

    for url in [
        format!(
            "https://steamcommunity.com/profiles/{}/stats/appid/{id}/achievements/?xml=1&l={steam_lang}",
            account.steam_id
        ),
        format!(
            "https://steamcommunity.com/profiles/{}/stats/appid/{id}/achievements/?xml=1",
            account.steam_id
        ),
    ] {
        if let Ok(resp) = client.get(&url).send().await {
            if resp.status().is_success() {
                if let Ok(xml) = resp.text().await {
                    if let Some(parsed) = parse_steam_achievements_xml(id, &xml) {
                        return Some(parsed);
                    }
                }
            }
        }
    }

    let clean_key = api_key.trim();
    if !clean_key.is_empty() {
        return fetch_achievements_web_api(&client, &account.steam_id, id, clean_key, steam_lang).await;
    }

    None
}

#[derive(Debug, serde::Deserialize, Default)]
struct OwnedGamesResponse {
    response: OwnedGamesBody,
}

#[derive(Debug, serde::Deserialize, Default)]
struct OwnedGamesBody {
    #[serde(default)]
    games: Vec<OwnedGameRaw>,
}

#[derive(Debug, serde::Deserialize, Default)]
struct OwnedGameRaw {
    appid: u64,
    #[serde(default)]
    name: String,
    #[serde(default)]
    playtime_forever: u64,
    #[serde(default)]
    playtime_2weeks: u64,
    #[serde(default)]
    rtime_last_played: u64,
}

pub fn parse_steam_owned_games_xml(xml: &str) -> Vec<crate::models::Game> {
    let mut out = Vec::new();
    for chunk in xml.split("<game>").skip(1) {
        let block = chunk.split("</game>").next().unwrap_or("");
        let Some(appid) = extract_xml_tag(block, "appID").filter(|s| !s.is_empty()) else {
            continue;
        };
        let Some(name) = extract_xml_tag(block, "name").filter(|s| !s.is_empty()) else {
            continue;
        };
        let hours_str = extract_xml_tag(block, "hoursOnRecord").unwrap_or_default();
        let hours_clean = hours_str.replace(',', "");
        let playtime_minutes = hours_clean
            .parse::<f64>()
            .map(|h| (h * 60.0).round() as u64)
            .unwrap_or(0);
        let (hero_url, logo_url, cover_url, icon_url) = crate::steam_local::steam_cdn_urls(&appid);
        out.push(crate::models::Game {
            id: appid.clone(),
            appid: Some(appid),
            name,
            source: "steam".to_string(),
            size_on_disk: 0,
            last_played: 0,
            playtime_minutes,
            playtime_2weeks_minutes: 0,
            exe_path: None,
            install_dir: None,
            hero_url,
            logo_url,
            cover_url,
            icon_url,
            is_favorite: false,
            tag: "Uninstalled".to_string(),
        });
    }
    out
}

pub async fn fetch_owned_steam_games(
    api_key: &str,
    steam_id: &str,
    installed_ids: &std::collections::HashSet<String>,
) -> Vec<crate::models::Game> {
    let active_acc = crate::steam_local::detect_active_steam_account();
    let effective_id = {
        let trimmed = steam_id.trim().to_string();
        if !trimmed.is_empty() {
            trimmed
        } else if let Some(ref acc) = active_acc {
            acc.steam_id.clone()
        } else {
            String::new()
        }
    };

    let Ok(client) = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .user_agent("Kuro-Launcher/1.6")
        .build()
    else {
        return Vec::new();
    };

    if !effective_id.is_empty() {
        let clean_key = api_key.trim();
        if !clean_key.is_empty() {
            let url = format!(
                "https://api.steampowered.com/IPlayerService/GetOwnedGames/v1/?key={clean_key}&steamid={effective_id}&include_appinfo=1&include_played_free_games=1"
            );
            if let Ok(resp) = client.get(&url).send().await {
                if resp.status().is_success() {
                    if let Ok(parsed) = resp.json::<OwnedGamesResponse>().await {
                        if !parsed.response.games.is_empty() {
                            return parsed
                                .response
                                .games
                                .into_iter()
                                .filter(|g| !g.name.trim().is_empty())
                                .map(|g| {
                                    let appid = g.appid.to_string();
                                    let (hero_url, logo_url, cover_url, icon_url) =
                                        crate::steam_local::steam_cdn_urls(&appid);
                                    crate::models::Game {
                                        id: appid.clone(),
                                        appid: Some(appid),
                                        name: g.name,
                                        source: "steam".to_string(),
                                        size_on_disk: 0,
                                        last_played: g.rtime_last_played,
                                        playtime_minutes: g.playtime_forever,
                                        playtime_2weeks_minutes: g.playtime_2weeks,
                                        exe_path: None,
                                        install_dir: None,
                                        hero_url,
                                        logo_url,
                                        cover_url,
                                        icon_url,
                                        is_favorite: false,
                                        tag: "Uninstalled".to_string(),
                                    }
                                })
                                .collect();
                        }
                    }
                }
            }
        }

        // Fallback 1: public Steam Community XML games list
        let xml_url = format!("https://steamcommunity.com/profiles/{effective_id}/games?tab=all&xml=1");
        if let Ok(resp) = client.get(&xml_url).send().await {
            if resp.status().is_success() {
                if let Ok(xml) = resp.text().await {
                    let parsed = parse_steam_owned_games_xml(&xml);
                    if !parsed.is_empty() {
                        return parsed;
                    }
                }
            }
        }
    }

    // Fallback 2 (works even on 100% private Steam profiles with zero API key):
    // Read all previously played/owned AppIDs from localconfig.vdf and resolve names via public Store API
    let Some(steam_path) = crate::steam_local::detect_steam_path() else {
        return Vec::new();
    };

    let mut local_map = active_acc
        .as_ref()
        .map(|acc| crate::steam_local::read_local_playtime(&steam_path, acc.account_id))
        .unwrap_or_default();

    if local_map.is_empty() {
        if let Ok(entries) = std::fs::read_dir(steam_path.join("userdata")) {
            for entry in entries.flatten() {
                if let Ok(acc_id) = entry.file_name().to_string_lossy().parse::<u64>() {
                    for (k, v) in crate::steam_local::read_local_playtime(&steam_path, acc_id) {
                        local_map.entry(k).or_insert(v);
                    }
                }
            }
        }
    }

    // Also include never-downloaded owned games from Steam's appcache/librarycache
    // (Steam caches artwork files/folders for every owned game in the user's library, even at 0h)
    let librarycache_dir = steam_path.join("appcache").join("librarycache");
    if let Ok(entries) = std::fs::read_dir(&librarycache_dir) {
        for entry in entries.flatten() {
            let fname = entry.file_name().to_string_lossy().to_string();
            let digits: String = fname.chars().take_while(|c| c.is_ascii_digit()).collect();
            if digits.len() >= 3 {
                local_map.entry(digits).or_insert(crate::steam_local::LocalPlaytime {
                    playtime_minutes: 0,
                    playtime_2weeks_minutes: 0,
                    last_played: 0,
                });
            }
        }
    }

    const IGNORED_TOOLS: &[&str] = &[
        "228980", "1070560", "1391110", "1493710", "1628350", "1826330", "2180100", "2348590",
        "250820", "431960", "1007", "2430",
    ];

    let mut candidates: Vec<(String, crate::steam_local::LocalPlaytime)> = local_map
        .into_iter()
        .filter(|(appid, _)| {
            !installed_ids.contains(appid)
                && appid.chars().all(|c| c.is_ascii_digit())
                && !IGNORED_TOOLS.contains(&appid.as_str())
        })
        .collect();

    candidates.sort_by(|a, b| {
        b.1.last_played
            .cmp(&a.1.last_played)
            .then_with(|| b.1.playtime_minutes.cmp(&a.1.playtime_minutes))
            .then_with(|| a.0.cmp(&b.0))
    });
    candidates.truncate(120);

    static STORE_NAME_CACHE: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashMap<String, Option<String>>>,
    > = std::sync::OnceLock::new();
    let cache = STORE_NAME_CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));

    let mut out = Vec::new();
    for chunk in candidates.chunks(12) {
        let mut handles = Vec::with_capacity(chunk.len());
        for (appid, pt) in chunk {
            let cached_name = cache.lock().ok().and_then(|m| m.get(appid).cloned());
            if let Some(opt_name) = cached_name {
                if let Some(name) = opt_name {
                    let (cdn_hero, cdn_logo, cdn_cover, cdn_icon) =
                        crate::steam_local::steam_cdn_urls(appid);
                    let (loc_hero, loc_logo, loc_cover, loc_icon) =
                        crate::steam_local::find_local_steam_art(&steam_path, appid);
                    out.push(crate::models::Game {
                        id: appid.clone(),
                        appid: Some(appid.clone()),
                        name,
                        source: "steam".to_string(),
                        size_on_disk: 0,
                        last_played: pt.last_played,
                        playtime_minutes: pt.playtime_minutes,
                        playtime_2weeks_minutes: pt.playtime_2weeks_minutes,
                        exe_path: None,
                        install_dir: None,
                        hero_url: loc_hero.unwrap_or(cdn_hero),
                        logo_url: loc_logo.unwrap_or(cdn_logo),
                        cover_url: loc_cover.unwrap_or(cdn_cover),
                        icon_url: loc_icon.unwrap_or(cdn_icon),
                        is_favorite: false,
                        tag: "Uninstalled".to_string(),
                    });
                }
                continue;
            }

            let client_c = client.clone();
            let appid_c = appid.clone();
            let pt_c = pt.clone();
            let sp_c = steam_path.clone();
            handles.push(tauri::async_runtime::spawn(async move {
                let url = format!(
                    "https://store.steampowered.com/api/appdetails?appids={appid_c}&filters=basic"
                );
                let resp = match client_c.get(&url).send().await {
                    Ok(r) if r.status().is_success() => r,
                    _ => return (appid_c, None, None),
                };
                let val: serde_json::Value = match resp.json().await {
                    Ok(v) => v,
                    Err(_) => return (appid_c, None, None),
                };
                let Some(entry) = val.get(&appid_c) else {
                    return (appid_c, Some(None), None);
                };
                if !entry.get("success").and_then(|s| s.as_bool()).unwrap_or(false) {
                    return (appid_c, Some(None), None);
                }
                let Some(data) = entry.get("data") else {
                    return (appid_c, Some(None), None);
                };
                let kind = data.get("type").and_then(|t| t.as_str()).unwrap_or("");
                if kind != "game" {
                    return (appid_c, Some(None), None);
                }
                let Some(name) = data
                    .get("name")
                    .and_then(|n| n.as_str())
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                else {
                    return (appid_c, Some(None), None);
                };
                let (cdn_hero, cdn_logo, cdn_cover, cdn_icon) =
                    crate::steam_local::steam_cdn_urls(&appid_c);
                let (loc_hero, loc_logo, loc_cover, loc_icon) =
                    crate::steam_local::find_local_steam_art(&sp_c, &appid_c);
                let game = crate::models::Game {
                    id: appid_c.clone(),
                    appid: Some(appid_c.clone()),
                    name: name.clone(),
                    source: "steam".to_string(),
                    size_on_disk: 0,
                    last_played: pt_c.last_played,
                    playtime_minutes: pt_c.playtime_minutes,
                    playtime_2weeks_minutes: pt_c.playtime_2weeks_minutes,
                    exe_path: None,
                    install_dir: None,
                    hero_url: loc_hero.unwrap_or(cdn_hero),
                    logo_url: loc_logo.unwrap_or(cdn_logo),
                    cover_url: loc_cover.unwrap_or(cdn_cover),
                    icon_url: loc_icon.unwrap_or(cdn_icon),
                    is_favorite: false,
                    tag: "Uninstalled".to_string(),
                };
                (appid_c, Some(Some(name)), Some(game))
            }));
        }
        for h in handles {
            if let Ok((appid_res, cache_val, game_opt)) = h.await {
                if let Some(cv) = cache_val {
                    if let Ok(mut m) = cache.lock() {
                        m.insert(appid_res, cv);
                    }
                }
                if let Some(game) = game_opt {
                    out.push(game);
                }
            }
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_xml_tag_cdata_and_plain() {
        let xml = r#"
<profile>
  <steamID><![CDATA[White Pegasus & Co]]></steamID>
  <onlineState>in-game</onlineState>
  <inGameInfo>
    <gameName><![CDATA[Counter-Strike 2]]></gameName>
  </inGameInfo>
</profile>
"#;
        assert_eq!(
            extract_xml_tag(xml, "steamID").as_deref(),
            Some("White Pegasus & Co")
        );
        assert_eq!(extract_xml_tag(xml, "onlineState").as_deref(), Some("in-game"));
        let ingame = extract_xml_tag(xml, "inGameInfo").unwrap();
        assert_eq!(
            extract_xml_tag(&ingame, "gameName").as_deref(),
            Some("Counter-Strike 2")
        );
    }

    #[test]
    fn test_parse_steam_achievements_xml() {
        let xml = r#"
<playerstats>
  <achievements>
    <achievement closed="0">
      <iconClosed>https://cdn.test/open1.jpg</iconClosed>
      <iconOpen>https://cdn.test/gray1.jpg</iconOpen>
      <name><![CDATA[Locked One]]></name>
      <apiname>ACH_LOCKED</apiname>
      <description><![CDATA[Do something hard]]></description>
    </achievement>
    <achievement closed="1">
      <iconClosed>https://cdn.test/win2.jpg</iconClosed>
      <iconOpen>https://cdn.test/gray2.jpg</iconOpen>
      <name><![CDATA[First Blood]]></name>
      <apiname>ACH_FIRST</apiname>
      <description><![CDATA[Win your first round]]></description>
      <unlockTimestamp>1730000000</unlockTimestamp>
    </achievement>
  </achievements>
</playerstats>
"#;
        let summary = parse_steam_achievements_xml("730", xml).expect("achievements summary");
        assert_eq!(summary.total, 2);
        assert_eq!(summary.unlocked, 1);
        assert_eq!(summary.percent, 50);
        assert_eq!(summary.achievements[0].name, "First Blood");
        assert!(summary.achievements[0].unlocked);
        assert_eq!(summary.achievements[0].unlock_time, Some(1730000000));
        assert_eq!(summary.achievements[1].icon_url, "https://cdn.test/gray1.jpg");
    }
}
