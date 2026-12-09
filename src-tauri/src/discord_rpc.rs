use serde_json::json;
#[cfg(target_os = "windows")]
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
#[cfg(unix)]
use std::os::unix::net::UnixStream;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

#[cfg(target_os = "windows")]
type IpcStream = File;
#[cfg(unix)]
type IpcStream = UnixStream;

use crate::models::DiscordRpcStatus;

/// Application ID officielle du launcher Kuro sur le portail développeur Discord.
pub const DEFAULT_DISCORD_CLIENT_ID: &str = "1579080376188411917";
pub const DISCORD_INVITE_URL: &str = "https://discord.gg/mnvFkqQ7j";
pub const KURO_WEBSITE_URL: &str = "https://blasteur1916.github.io/kuro-launcher/";

struct DiscordRpcState {
    pipe: Option<IpcStream>,
    connected_client_id: String,
    last_game: Option<String>,
    session_start_unix: Option<u64>,
    connected: bool,
    status: String,
    seq: u64,
}

impl Default for DiscordRpcState {
    fn default() -> Self {
        Self {
            pipe: None,
            connected_client_id: String::new(),
            last_game: None,
            session_start_unix: None,
            connected: false,
            status: "Désactivé".to_string(),
            seq: 1,
        }
    }
}

static RPC_STATE: OnceLock<Mutex<DiscordRpcState>> = OnceLock::new();

fn state_mutex() -> &'static Mutex<DiscordRpcState> {
    RPC_STATE.get_or_init(|| Mutex::new(DiscordRpcState::default()))
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn encode_ipc_frame(opcode: u32, payload: &str) -> Vec<u8> {
    let bytes = payload.as_bytes();
    let len = bytes.len() as u32;
    let mut frame = Vec::with_capacity(8 + bytes.len());
    frame.extend_from_slice(&opcode.to_le_bytes());
    frame.extend_from_slice(&len.to_le_bytes());
    frame.extend_from_slice(bytes);
    frame
}

fn read_ipc_frame(file: &mut IpcStream) -> Option<(u32, String)> {
    let mut header = [0u8; 8];
    file.read_exact(&mut header).ok()?;
    let opcode = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
    let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
    if len == 0 || len > 512 * 1024 {
        return None;
    }
    let mut body = vec![0u8; len];
    file.read_exact(&mut body).ok()?;
    Some((opcode, String::from_utf8_lossy(&body).to_string()))
}

#[cfg(target_os = "windows")]
fn try_connect_pipe(client_id: &str) -> Result<IpcStream, String> {
    for idx in 0..=9 {
        let pipe_path = format!(r"\\.\pipe\discord-ipc-{idx}");
        let Ok(mut file) = OpenOptions::new().read(true).write(true).open(&pipe_path) else {
            continue;
        };

        let handshake = json!({
            "v": 1,
            "client_id": client_id,
        })
        .to_string();
        let frame = encode_ipc_frame(0, &handshake);
        if file.write_all(&frame).is_err() || file.flush().is_err() {
            continue;
        }
        if let Some((op, _body)) = read_ipc_frame(&mut file) {
            if op == 1 {
                return Ok(file);
            }
        }
    }
    Err("Discord non détecté en cours d'exécution".to_string())
}

/// Sandboxed Discord clients expose their IPC socket in a per-app folder of
/// the runtime dir instead of its root.
#[cfg(unix)]
const DISCORD_IPC_SUBDIRS: &[&str] = &[
    "",
    "app/com.discordapp.Discord",
    "app/com.discordapp.DiscordCanary",
    "app/com.discordapp.DiscordPTB",
    "app/dev.vencord.Vesktop",
    "snap.discord",
    "snap.discord-canary",
];

/// Every socket path to try, in order, for the given base directories.
#[cfg(unix)]
pub fn discord_ipc_candidates(base_dirs: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for dir in base_dirs {
        let clean_dir = dir.trim_end_matches('/');
        if clean_dir.is_empty() {
            continue;
        }
        for sub in DISCORD_IPC_SUBDIRS {
            let folder = if sub.is_empty() {
                clean_dir.to_string()
            } else {
                format!("{clean_dir}/{sub}")
            };
            for idx in 0..=9 {
                let path = format!("{folder}/discord-ipc-{idx}");
                if !out.contains(&path) {
                    out.push(path);
                }
            }
        }
    }
    out
}

#[cfg(unix)]
fn discord_ipc_base_dirs() -> Vec<String> {
    use std::os::unix::fs::MetadataExt;
    // Without XDG_RUNTIME_DIR (e.g. started outside a login session) fall back
    // to the systemd default /run/user/<uid>.
    let run_user = std::fs::metadata("/proc/self")
        .ok()
        .map(|m| format!("/run/user/{}", m.uid()));
    [
        std::env::var("XDG_RUNTIME_DIR").ok(),
        run_user,
        std::env::var("TMPDIR").ok(),
        Some("/tmp".to_string()),
    ]
    .into_iter()
    .flatten()
    .collect()
}

#[cfg(unix)]
fn try_connect_pipe(client_id: &str) -> Result<IpcStream, String> {
    for sock_path in discord_ipc_candidates(&discord_ipc_base_dirs()) {
        {
            let Ok(mut stream) = UnixStream::connect(&sock_path) else {
                continue;
            };
            let handshake = json!({
                "v": 1,
                "client_id": client_id,
            })
            .to_string();
            let frame = encode_ipc_frame(0, &handshake);
            if stream.write_all(&frame).is_err() || stream.flush().is_err() {
                continue;
            }
            if let Some((op, _body)) = read_ipc_frame(&mut stream) {
                if op == 1 {
                    return Ok(stream);
                }
            }
        }
    }
    Err("Discord non détecté en cours d'exécution".to_string())
}

pub fn build_activity_json(
    active_game: Option<&str>,
    start_unix: Option<u64>,
    clear: bool,
) -> serde_json::Value {
    if clear {
        return serde_json::Value::Null;
    }

    let ts = start_unix.unwrap_or_else(now_unix);
    let buttons = json!([
        {
            "label": "Join the Discord",
            "url": DISCORD_INVITE_URL
        },
        {
            "label": "Website",
            "url": KURO_WEBSITE_URL
        }
    ]);

    match active_game {
        Some(game_name) => json!({
            "details": format!("Joue à {game_name}"),
            "state": "Session en cours",
            "timestamps": {
                "start": ts
            },
            "assets": {
                "large_image": "logo",
                "large_text": "Kuro"
            },
            "buttons": buttons
        }),
        None => json!({
            "details": "Dans Kuro",
            "state": "Navigation dans la bibliothèque",
            "timestamps": {
                "start": ts
            },
            "assets": {
                "large_image": "logo",
                "large_text": "Kuro"
            },
            "buttons": buttons
        }),
    }
}

fn send_activity_payload(
    pipe: &mut IpcStream,
    seq: u64,
    active_game: Option<&str>,
    start_unix: Option<u64>,
    clear: bool,
) -> Result<(), String> {
    let pid = std::process::id();
    let activity = build_activity_json(active_game, start_unix, clear);

    let cmd = json!({
        "cmd": "SET_ACTIVITY",
        "args": {
            "pid": pid,
            "activity": activity,
        },
        "nonce": format!("sl-{seq}")
    })
    .to_string();

    let frame = encode_ipc_frame(1, &cmd);
    pipe.write_all(&frame)
        .and_then(|_| pipe.flush())
        .map_err(|e| format!("Écriture IPC Discord échouée: {e}"))?;

    if let Some((_, body)) = read_ipc_frame(pipe) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&body) {
            if v.get("evt").and_then(|e| e.as_str()) == Some("ERROR") {
                let msg = v
                    .get("data")
                    .and_then(|d| d.get("message"))
                    .and_then(|m| m.as_str())
                    .unwrap_or("Erreur IPC Discord");
                return Err(format!("Discord: {msg}"));
            }
        }
    }
    Ok(())
}

pub fn sync_discord_presence(_enabled: bool, _client_id: &str, active_game: Option<&str>) {
    let clean_id = DEFAULT_DISCORD_CLIENT_ID.trim();
    let mut guard = state_mutex().lock().unwrap_or_else(|e| e.into_inner());

    if clean_id.len() < 15 || !clean_id.chars().all(|c| c.is_ascii_digit()) {
        guard.pipe = None;
        guard.connected_client_id.clear();
        guard.connected = false;
        guard.status = "Application ID Discord requis".to_string();
        return;
    }

    let next_game_opt = active_game
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());

    let client_changed = guard.connected_client_id != clean_id;
    let game_changed = guard.last_game != next_game_opt;
    let needs_connect = client_changed || guard.pipe.is_none();

    if needs_connect {
        guard.pipe = None;
        match try_connect_pipe(clean_id) {
            Ok(pipe) => {
                guard.pipe = Some(pipe);
                guard.connected_client_id = clean_id.to_string();
                guard.connected = true;
            }
            Err(err) => {
                guard.connected = false;
                guard.status = err;
                return;
            }
        }
    }

    if game_changed || needs_connect {
        if game_changed || guard.session_start_unix.is_none() {
            guard.session_start_unix = Some(now_unix());
        }
        guard.last_game = next_game_opt.clone();

        let seq = guard.seq;
        guard.seq += 1;
        let start_ts = guard.session_start_unix;

        if let Some(mut pipe) = guard.pipe.take() {
            let res = send_activity_payload(
                &mut pipe,
                seq,
                next_game_opt.as_deref(),
                start_ts,
                false,
            );
            match res {
                Ok(()) => {
                    guard.pipe = Some(pipe);
                    guard.connected = true;
                }
                Err(_) => {
                    // Attempt one immediate reconnect in case Discord restarted
                    if let Ok(mut reconnected) = try_connect_pipe(clean_id) {
                        match send_activity_payload(
                            &mut reconnected,
                            seq + 1,
                            next_game_opt.as_deref(),
                            start_ts,
                            false,
                        ) {
                            Ok(()) => {
                                guard.seq += 1;
                                guard.pipe = Some(reconnected);
                                guard.connected = true;
                            }
                            Err(err2) => {
                                guard.connected = false;
                                guard.status = err2;
                                return;
                            }
                        }
                    } else {
                        guard.connected = false;
                        guard.status = "Discord non détecté en cours d'exécution".to_string();
                        return;
                    }
                }
            }
        }
    }

    guard.status = match &guard.last_game {
        Some(g) => format!("Connecté · {g}"),
        None => "Connecté · Dans Kuro".to_string(),
    };
}

pub fn get_discord_rpc_status() -> DiscordRpcStatus {
    let guard = state_mutex().lock().unwrap_or_else(|e| e.into_inner());
    DiscordRpcStatus {
        connected: guard.connected,
        status: guard.status.clone(),
        active_game: guard.last_game.clone(),
    }
}

pub fn disconnect_discord_rpc() {
    let mut guard = state_mutex().lock().unwrap_or_else(|e| e.into_inner());
    let seq = guard.seq;
    guard.seq += 1;
    if let Some(ref mut pipe) = guard.pipe {
        let _ = send_activity_payload(pipe, seq, None, None, true);
    }
    guard.pipe = None;
    guard.connected = false;
    guard.last_game = None;
    guard.session_start_unix = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn test_discord_ipc_candidates_cover_flatpak_and_snap() {
        let c = discord_ipc_candidates(&["/run/user/1000/".to_string(), "/tmp".to_string()]);
        assert_eq!(c.first().map(String::as_str), Some("/run/user/1000/discord-ipc-0"));
        assert!(c.contains(&"/run/user/1000/app/com.discordapp.Discord/discord-ipc-0".to_string()));
        assert!(c.contains(&"/run/user/1000/snap.discord/discord-ipc-3".to_string()));
        assert!(c.contains(&"/tmp/discord-ipc-9".to_string()));
    }

    #[test]
    fn test_encode_ipc_frame_format() {
        let payload = r#"{"v":1,"client_id":"123"}"#;
        let frame = encode_ipc_frame(0, payload);
        assert_eq!(&frame[0..4], &0u32.to_le_bytes());
        assert_eq!(&frame[4..8], &(payload.len() as u32).to_le_bytes());
        assert_eq!(&frame[8..], payload.as_bytes());
    }

    #[test]
    fn test_launcher_activity_payload_not_null() {
        let idle = build_activity_json(None, Some(1_700_000_000), false);
        assert_eq!(idle["details"], "Dans Kuro");
        assert_eq!(idle["state"], "Navigation dans la bibliothèque");
        assert_eq!(idle["assets"]["large_image"], "logo");
        assert_eq!(idle["assets"]["large_text"], "Kuro");
        assert_eq!(idle["timestamps"]["start"], 1_700_000_000);
        assert_eq!(idle["buttons"][0]["label"], "Join the Discord");
        assert_eq!(idle["buttons"][0]["url"], DISCORD_INVITE_URL);
        assert_eq!(idle["buttons"][1]["label"], "Website");
        assert_eq!(idle["buttons"][1]["url"], KURO_WEBSITE_URL);

        let playing = build_activity_json(Some("Hades"), Some(1_700_000_123), false);
        assert_eq!(playing["details"], "Joue à Hades");
        assert_eq!(playing["state"], "Session en cours");
        assert_eq!(playing["assets"]["large_text"], "Kuro");
        assert_eq!(playing["buttons"][0]["label"], "Join the Discord");
        assert_eq!(playing["buttons"][1]["label"], "Website");

        let cleared = build_activity_json(None, None, true);
        assert!(cleared.is_null());
    }
}
