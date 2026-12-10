//! VALORANT has no game-event API for third-party apps, so kills are read from
//! the kill feed (OCR) and matched against the signed-in player's Riot name.
//! The Riot Client's local API (its lockfile) gives that name and whether a
//! match is being played (`sessionLoopState`), which brackets a match for the
//! end-of-match clip recap and keeps menus / agent select out of the OCR.

use serde_json::Value;

use crate::ocr::OcrWord;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

struct RiotApi {
    port: String,
    auth: String,
}

fn lockfile_path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(|d| PathBuf::from(d).join("Riot Games").join("Riot Client").join("Config").join("lockfile"))
}

fn base64_encode(input: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(T[(n >> (18 - 6 * i) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// `Riot Client:<pid>:<port>:<password>:https`
fn riot_api() -> Option<RiotApi> {
    let raw = std::fs::read_to_string(lockfile_path()?).ok()?;
    let parts: Vec<&str> = raw.trim().split(':').collect();
    if parts.len() < 5 {
        return None;
    }
    Some(RiotApi {
        port: parts[2].to_string(),
        auth: format!("Basic {}", base64_encode(format!("riot:{}", parts[3]).as_bytes())),
    })
}

fn get_json(path: &str) -> Option<Value> {
    let api = riot_api()?;
    let client = reqwest::Client::builder()
        // The local API uses Riot's self-signed certificate on 127.0.0.1 only.
        .danger_accept_invalid_certs(true)
        .timeout(Duration::from_millis(1500))
        .build()
        .ok()?;
    let url = format!("https://127.0.0.1:{}{path}", api.port);
    tauri::async_runtime::block_on(async {
        let resp = client.get(url).header("Authorization", api.auth).send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        resp.json::<Value>().await.ok()
    })
}

/// Signed-in player: (Riot game name, puuid). Cached once found.
pub fn local_player() -> Option<(String, String)> {
    static CACHE: Mutex<Option<(String, String)>> = Mutex::new(None);
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if cache.is_none() {
        let session = get_json("/chat/v1/session")?;
        let name = session.get("game_name")?.as_str()?.trim().to_string();
        let puuid = session.get("puuid")?.as_str()?.to_string();
        if name.is_empty() {
            return None;
        }
        *cache = Some((name, puuid));
    }
    cache.clone()
}

/// "MENUS", "PREGAME" (agent select) or "INGAME".
pub fn session_loop_state() -> Option<String> {
    let (_, puuid) = local_player()?;
    let presences = get_json("/chat/v4/presences")?;
    let mine = presences.get("presences")?.as_array()?.iter().find(|p| {
        p.get("puuid").and_then(Value::as_str) == Some(puuid.as_str())
            && p.get("product").and_then(Value::as_str) == Some("valorant")
    })?;
    let private = mine.get("private")?.as_str()?;
    let decoded = crate::epic_local::decode_base64(private)?;
    let json: Value = serde_json::from_slice(&decoded).ok()?;
    json.get("matchPresenceData")
        .and_then(|m| m.get("sessionLoopState"))
        .or_else(|| json.get("sessionLoopState"))
        .and_then(Value::as_str)
        .map(str::to_string)
}

fn norm(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Victims of the player's kills in one kill-feed frame. Each feed row reads
/// "Killer [weapon] Victim": OCR words are grouped into rows by height, and a
/// row is a kill when the player's name has another name to its right (when
/// it is the rightmost name, the player is the victim). Each victim is keyed by
/// its last word: OCR noise around the player's own symbols stays out of it.
pub fn kill_feed_victims(words: &[OcrWord], player: &str) -> Vec<String> {
    let Some(first) = player.split_whitespace().map(norm).find(|t| !t.is_empty()) else {
        return Vec::new();
    };
    let mut sorted: Vec<&OcrWord> = words.iter().filter(|w| !norm(&w.text).is_empty()).collect();
    sorted.sort_by(|a, b| a.y.total_cmp(&b.y));

    let mut rows: Vec<Vec<&OcrWord>> = Vec::new();
    for w in sorted {
        let center = w.y + w.h / 2.0;
        match rows.last_mut() {
            Some(row) if (row[0].y + row[0].h / 2.0 - center).abs() < row[0].h.max(w.h) * 0.6 => row.push(w),
            _ => rows.push(vec![w]),
        }
    }

    let mut victims = Vec::new();
    for mut row in rows {
        row.sort_by(|a, b| a.x.total_cmp(&b.x));
        let Some(pos) = row.iter().position(|w| norm(&w.text) == first) else {
            continue;
        };
        if let Some(victim) = row[pos + 1..]
            .iter()
            .map(|w| norm(&w.text))
            .rfind(|t| t.chars().count() >= 2 && *t != first)
        {
            victims.push(victim);
        }
    }
    victims
}

/// Counts each kill once: a feed entry stays on screen for several seconds,
/// so it shows up in several frames and segments.
#[derive(Default)]
pub struct KillFeedTracker {
    recent: Vec<(String, Instant)>,
}

impl KillFeedTracker {
    pub fn new_kills(&mut self, victims: &[String], now: Instant) -> u32 {
        const REMEMBER: Duration = Duration::from_secs(9);
        self.recent.retain(|(_, t)| now.duration_since(*t) < REMEMBER);
        let mut found = 0;
        for v in victims {
            if !self.recent.iter().any(|(seen, _)| seen == v) {
                self.recent.push((v.clone(), now));
                found += 1;
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_reference() {
        assert_eq!(base64_encode(b"riot:abc"), "cmlvdDphYmM=");
        assert_eq!(base64_encode(b"ab"), "YWI=");
        assert_eq!(base64_encode(b"abc"), "YWJj");
    }

    fn w(text: &str, x: f32, y: f32) -> OcrWord {
        OcrWord { text: text.to_string(), x, y, h: 20.0 }
    }

    #[test]
    fn reads_kills_not_deaths_from_feed_rows() {
        let frame = vec![
            // Row 1: "Brave ツ [Sheriff] Me ミ": the player died.
            w("Bravey", 330.0, 30.0),
            w("Me", 480.0, 31.0),
            // Row 2: "Me ミ [Vandal] Sova": the player's kill, symbol read as noise.
            w("Me", 300.0, 75.0),
            w("三", 330.0, 76.0),
            w("Sova", 480.0, 74.0),
            // Row 3: a teammate's kill.
            w("Enzo", 300.0, 120.0),
            w("Omen", 480.0, 120.0),
        ];
        assert_eq!(kill_feed_victims(&frame, "Me ミ"), vec!["sova".to_string()]);
    }

    #[test]
    fn counts_each_kill_once() {
        let mut t = KillFeedTracker::default();
        let t0 = Instant::now();
        assert_eq!(t.new_kills(&["sova".into()], t0), 1);
        assert_eq!(t.new_kills(&["sova".into()], t0 + Duration::from_secs(2)), 0);
        assert_eq!(t.new_kills(&["sova".into(), "omen".into()], t0 + Duration::from_secs(3)), 1);
        // Same agent killed again next round: counted again.
        assert_eq!(t.new_kills(&["sova".into()], t0 + Duration::from_secs(40)), 1);
    }
}
