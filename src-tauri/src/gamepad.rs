//! Controller support (Xbox, PlayStation, Switch Pro and generic pads via gilrs).
//!
//! A background thread reads every connected pad and turns its input into
//! high-level UI actions ("up", "confirm", "back"...) emitted to the frontend
//! as `gamepad-action` events. Navigation is only forwarded while the Kuro
//! window has focus, so playing a game with the pad never clicks around in the
//! launcher. The "home" shortcut (Guide button, or View + Menu held together)
//! brings Kuro to the front from anywhere.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use gilrs::{Axis, Button, EventType, Gilrs};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

static ENABLED: AtomicBool = AtomicBool::new(true);
static HOME_SHORTCUT: AtomicBool = AtomicBool::new(true);
static CONNECTED: AtomicBool = AtomicBool::new(false);

const STICK_THRESHOLD: f32 = 0.55;
const REPEAT_DELAY: Duration = Duration::from_millis(380);
const REPEAT_RATE: Duration = Duration::from_millis(140);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PadAction {
    Up,
    Down,
    Left,
    Right,
    Confirm,
    Back,
    Favorite,
    Secondary,
    PrevTab,
    NextTab,
    Menu,
    Home,
}

#[derive(Debug, Clone, Serialize)]
struct PadEventPayload {
    action: PadAction,
    /// True for auto-repeat while a direction is held.
    repeat: bool,
}

pub fn apply_settings(enabled: bool, home_shortcut: bool) {
    ENABLED.store(enabled, Ordering::Relaxed);
    HOME_SHORTCUT.store(home_shortcut, Ordering::Relaxed);
}

pub fn is_connected() -> bool {
    CONNECTED.load(Ordering::Relaxed)
}

/// Maps a button press to a UI action (None for buttons handled elsewhere).
pub fn button_action(button: Button) -> Option<PadAction> {
    Some(match button {
        Button::DPadUp => PadAction::Up,
        Button::DPadDown => PadAction::Down,
        Button::DPadLeft => PadAction::Left,
        Button::DPadRight => PadAction::Right,
        Button::South => PadAction::Confirm,
        Button::East => PadAction::Back,
        Button::North => PadAction::Favorite,
        Button::West => PadAction::Secondary,
        Button::LeftTrigger => PadAction::PrevTab,
        Button::RightTrigger => PadAction::NextTab,
        Button::Start => PadAction::Menu,
        Button::Mode => PadAction::Home,
        _ => return None,
    })
}

/// Direction of the left stick, if pushed past the threshold.
/// gilrs reports Y as positive when pushed up.
pub fn stick_direction(x: f32, y: f32) -> Option<PadAction> {
    if x.abs() < STICK_THRESHOLD && y.abs() < STICK_THRESHOLD {
        return None;
    }
    Some(if x.abs() > y.abs() {
        if x > 0.0 {
            PadAction::Right
        } else {
            PadAction::Left
        }
    } else if y > 0.0 {
        PadAction::Up
    } else {
        PadAction::Down
    })
}

fn is_direction(a: PadAction) -> bool {
    matches!(a, PadAction::Up | PadAction::Down | PadAction::Left | PadAction::Right)
}

fn main_window_focused(app: &AppHandle) -> bool {
    app.get_webview_window("main")
        .and_then(|w| w.is_focused().ok())
        .unwrap_or(false)
}

fn bring_to_front(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn emit(app: &AppHandle, action: PadAction, repeat: bool) {
    if action == PadAction::Home {
        if HOME_SHORTCUT.load(Ordering::Relaxed) {
            bring_to_front(app);
            let _ = app.emit("gamepad-action", PadEventPayload { action, repeat });
        }
        return;
    }
    if main_window_focused(app) {
        let _ = app.emit("gamepad-action", PadEventPayload { action, repeat });
    }
}

pub fn start_gamepad_thread(app: AppHandle) {
    std::thread::spawn(move || {
        let mut gilrs = match Gilrs::new() {
            Ok(g) => g,
            Err(gilrs::Error::NotImplemented(g)) => g,
            Err(e) => {
                eprintln!("[gamepad] unavailable: {e}");
                return;
            }
        };
        CONNECTED.store(gilrs.gamepads().next().is_some(), Ordering::Relaxed);

        // Held direction (d-pad or stick) and when it should repeat next.
        let mut held: Option<(PadAction, Instant)> = None;
        let mut stick = (0.0f32, 0.0f32);
        let mut select_down = false;
        let mut start_down = false;

        loop {
            let event = gilrs.next_event_blocking(Some(Duration::from_millis(50)));

            if let Some(ev) = event {
                if !ENABLED.load(Ordering::Relaxed) {
                    continue;
                }
                match ev.event {
                    EventType::Connected | EventType::Disconnected => {
                        CONNECTED.store(gilrs.gamepads().next().is_some(), Ordering::Relaxed);
                        let _ = app.emit("gamepad-connection", is_connected());
                    }
                    EventType::ButtonPressed(button, _) => {
                        match button {
                            Button::Select => select_down = true,
                            Button::Start => start_down = true,
                            _ => {}
                        }
                        // View + Menu together = home shortcut (Xbox pads on
                        // Windows do not expose the Guide button).
                        if select_down && start_down {
                            emit(&app, PadAction::Home, false);
                            continue;
                        }
                        if let Some(action) = button_action(button) {
                            emit(&app, action, false);
                            if is_direction(action) {
                                held = Some((action, Instant::now() + REPEAT_DELAY));
                            }
                        }
                    }
                    EventType::ButtonReleased(button, _) => {
                        match button {
                            Button::Select => select_down = false,
                            Button::Start => start_down = false,
                            _ => {}
                        }
                        if let (Some(action), Some((h, _))) = (button_action(button), held) {
                            if action == h {
                                held = None;
                            }
                        }
                    }
                    EventType::AxisChanged(axis, value, _) => {
                        let before = stick_direction(stick.0, stick.1);
                        match axis {
                            Axis::LeftStickX => stick.0 = value,
                            Axis::LeftStickY => stick.1 = value,
                            _ => continue,
                        }
                        let after = stick_direction(stick.0, stick.1);
                        if after != before {
                            match after {
                                Some(dir) => {
                                    emit(&app, dir, false);
                                    held = Some((dir, Instant::now() + REPEAT_DELAY));
                                }
                                None => held = None,
                            }
                        }
                    }
                    _ => {}
                }
            }

            if let Some((dir, next)) = held {
                if Instant::now() >= next && ENABLED.load(Ordering::Relaxed) {
                    emit(&app, dir, true);
                    held = Some((dir, Instant::now() + REPEAT_RATE));
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_buttons_and_stick() {
        assert_eq!(button_action(Button::South), Some(PadAction::Confirm));
        assert_eq!(button_action(Button::East), Some(PadAction::Back));
        assert_eq!(button_action(Button::RightTrigger), Some(PadAction::NextTab));
        assert_eq!(button_action(Button::Select), None);
        assert_eq!(stick_direction(0.1, 0.2), None);
        assert_eq!(stick_direction(0.9, 0.3), Some(PadAction::Right));
        assert_eq!(stick_direction(-0.2, 0.8), Some(PadAction::Up));
        assert_eq!(stick_direction(0.1, -0.7), Some(PadAction::Down));
    }

    #[test]
    fn payload_serializes_snake_case() {
        let json = serde_json::to_string(&PadEventPayload {
            action: PadAction::NextTab,
            repeat: false,
        })
        .unwrap();
        assert_eq!(json, r#"{"action":"next_tab","repeat":false}"#);
    }
}
