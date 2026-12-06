use serde::Serialize;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::storage::load_settings;

const OVERLAY_W: f64 = 368.0;
const OVERLAY_H: f64 = 92.0;

#[derive(Debug, Clone, Serialize)]
pub struct OverlayToastPayload {
    pub id: u64,
    pub kind: String,
    pub title: String,
    pub subtitle: String,
    pub duration_ms: u64,
}

static LATEST_TOAST: OnceLock<Mutex<Option<OverlayToastPayload>>> = OnceLock::new();
static OVERLAY_GEN: AtomicU64 = AtomicU64::new(0);

fn toast_store() -> &'static Mutex<Option<OverlayToastPayload>> {
    LATEST_TOAST.get_or_init(|| Mutex::new(None))
}

pub fn get_latest_overlay_toast() -> Option<OverlayToastPayload> {
    toast_store().lock().ok().and_then(|g| g.clone())
}

fn trigger_overlay_internal(
    app: &AppHandle,
    kind: String,
    title: String,
    subtitle: String,
    duration_ms: u64,
    position: String,
) {
    let id = OVERLAY_GEN.fetch_add(1, Ordering::Relaxed) + 1;
    let payload = OverlayToastPayload {
        id,
        kind,
        title,
        subtitle,
        duration_ms,
    };

    if let Ok(mut g) = toast_store().lock() {
        *g = Some(payload.clone());
    }

    let app_handle = app.clone();
    std::thread::spawn(move || {
        let win = if let Some(existing) = app_handle.get_webview_window("overlay") {
            existing
        } else {
            let Ok(created) = WebviewWindowBuilder::new(
                &app_handle,
                "overlay",
                WebviewUrl::App("index.html?overlay=1".into()),
            )
            .title("Overlay")
            .inner_size(OVERLAY_W, OVERLAY_H)
            .decorations(false)
            .transparent(true)
            .always_on_top(true)
            .skip_taskbar(true)
            .resizable(false)
            .focused(false)
            .shadow(false)
            .visible(false)
            .build()
            else {
                return;
            };
            // Brief wait on first creation so WebView2 listener mounts cleanly
            std::thread::sleep(Duration::from_millis(220));
            created
        };

        if let Ok(Some(mon)) = app_handle.primary_monitor() {
            let scale = mon.scale_factor().max(1.0);
            let sw = mon.size().width as f64 / scale;
            let sh = mon.size().height as f64 / scale;
            let margin = 24.0;
            let (x, y) = match position.as_str() {
                "top-left" => (margin, margin),
                "bottom-left" => (margin, (sh - OVERLAY_H - margin).max(margin)),
                "bottom-right" => (
                    (sw - OVERLAY_W - margin).max(margin),
                    (sh - OVERLAY_H - margin).max(margin),
                ),
                _ => ((sw - OVERLAY_W - margin).max(margin), margin),
            };
            let _ = win.set_position(tauri::Position::Logical(tauri::LogicalPosition::new(x, y)));
        }

        let _ = win.set_ignore_cursor_events(true);
        let _ = win.show();
        let _ = win.emit("overlay-toast", payload.clone());

        std::thread::sleep(Duration::from_millis(duration_ms + 320));
        if OVERLAY_GEN.load(Ordering::Relaxed) == id {
            if let Some(w) = app_handle.get_webview_window("overlay") {
                let _ = w.hide();
            }
        }
    });
}

pub fn show_overlay_notification(
    app: &AppHandle,
    kind: &str,
    title: String,
    subtitle: String,
) {
    let cap = load_settings(app).capture;
    if !cap.overlay_enabled {
        return;
    }
    trigger_overlay_internal(
        app,
        kind.to_string(),
        title,
        subtitle,
        3600,
        cap.overlay_position,
    );
}

pub fn show_overlay_notification_force(
    app: &AppHandle,
    kind: &str,
    title: String,
    subtitle: String,
) {
    let cap = load_settings(app).capture;
    trigger_overlay_internal(
        app,
        kind.to_string(),
        title,
        subtitle,
        3600,
        cap.overlay_position,
    );
}
