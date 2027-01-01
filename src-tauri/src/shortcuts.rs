//! Global keyboard shortcuts for toggling capture pause and HUD visibility.
//!
//! All `tauri_plugin_global_shortcut` calls are offloaded to a background worker
//! serialized by a mutex because `tauri-plugin-global-shortcut` dispatches to
//! the macOS main thread and synchronously waits for completion (which would
//! deadlock if invoked directly on the main thread during `setup` or menu events).

use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::{
    keystroke::log,
    settings::{self, Settings},
    tray,
};

pub(crate) const DEFAULT_SHORTCUT_TOGGLE_PAUSE: &str = "CommandOrControl+Alt+Shift+P";
pub(crate) const DEFAULT_SHORTCUT_TOGGLE_HUD: &str = "CommandOrControl+Alt+Shift+H";
pub(crate) const STATUS_CHANGED_EVENT: &str = "shortcuts-status-changed";

const MAX_SHORTCUT_LEN: usize = 64;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ShortcutStatus {
    pub(crate) pause_registered: bool,
    pub(crate) hud_registered: bool,
    pub(crate) error: Option<String>,
}

#[derive(Default)]
pub(crate) struct ShortcutsState {
    status: Mutex<ShortcutStatus>,
    /// Serializes background global-shortcut re-registration so rapid setting
    /// changes always finish in strict order without racing `unregister_all`.
    sync_lock: Mutex<()>,
}

impl ShortcutsState {
    fn lock_status(&self) -> MutexGuard<'_, ShortcutStatus> {
        self.status.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn status(&self) -> ShortcutStatus {
        self.lock_status().clone()
    }

    fn set_status(&self, next: ShortcutStatus) {
        *self.lock_status() = next;
    }
}

/// Validates and normalizes a shortcut string.
/// Empty strings are valid and mean that individual shortcut is disabled.
pub(crate) fn validate_shortcut(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    if trimmed.len() > MAX_SHORTCUT_LEN {
        return Err(format!(
            "Shortcut '{trimmed}' exceeds maximum length of {MAX_SHORTCUT_LEN} characters."
        ));
    }
    if trimmed.chars().any(char::is_control) {
        return Err("Shortcut contains forbidden control characters.".to_string());
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        trimmed
            .parse::<tauri_plugin_global_shortcut::Shortcut>()
            .map_err(|error| format!("Invalid shortcut '{trimmed}': {error}"))?;
    }

    Ok(trimmed.to_string())
}

/// Sanitizes a persisted shortcut loaded from `settings.json`, falling back to
/// `fallback` if corrupted so startup never fails.
pub(crate) fn sanitize_stored_shortcut(raw: String, fallback: &str) -> String {
    validate_shortcut(&raw).unwrap_or_else(|_| fallback.to_string())
}

/// Schedules global shortcut synchronization off the main thread.
pub(crate) fn sync(app: &AppHandle, settings: &Settings) {
    let app_handle = app.clone();
    let enabled = settings.global_shortcuts_enabled;
    let pause_str = settings.shortcut_toggle_pause.clone();
    let hud_str = settings.shortcut_toggle_hud.clone();

    tauri::async_runtime::spawn_blocking(move || {
        sync_blocking(&app_handle, enabled, &pause_str, &hud_str);
    });
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn sync_blocking(app: &AppHandle, enabled: bool, pause_str: &str, hud_str: &str) {
    use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

    let state = app.state::<ShortcutsState>();
    let _guard = state
        .sync_lock
        .lock()
        .unwrap_or_else(PoisonError::into_inner);

    let manager = app.global_shortcut();
    if let Err(error) = manager.unregister_all() {
        log(format!(
            "could not clear previous global shortcuts: {error}"
        ));
    }

    let mut status = ShortcutStatus::default();
    let mut errors: Vec<String> = Vec::new();

    if enabled {
        let pause_parsed = parse_optional_shortcut("Pause Capture", pause_str, &mut errors);
        let hud_parsed = parse_optional_shortcut("Show/Hide HUD", hud_str, &mut errors);

        let same_binding = match (pause_parsed, hud_parsed) {
            (Some(p), Some(h)) if p.id() == h.id() => {
                errors.push(
                    "Pause Capture and Show/Hide HUD cannot share the same shortcut.".to_string(),
                );
                true
            }
            _ => false,
        };

        if let Some(shortcut) = pause_parsed {
            match manager.on_shortcut(shortcut, |app, _shortcut, event| {
                if event.state == ShortcutState::Pressed {
                    let current = settings::current(app);
                    settings::pause(app, !current.paused);
                }
            }) {
                Ok(()) => status.pause_registered = true,
                Err(error) => {
                    let msg =
                        format!("Could not register Pause Capture shortcut ({pause_str}): {error}");
                    log(&msg);
                    errors.push(msg);
                }
            }
        }

        if !same_binding && let Some(shortcut) = hud_parsed {
            match manager.on_shortcut(shortcut, |app, _shortcut, event| {
                if event.state == ShortcutState::Pressed {
                    let current = settings::current(app);
                    if let Err(error) = settings::show_window(app, !current.window_visible) {
                        log(format!("could not toggle HUD via global shortcut: {error}"));
                    }
                }
            }) {
                Ok(()) => status.hud_registered = true,
                Err(error) => {
                    let msg =
                        format!("Could not register Show/Hide HUD shortcut ({hud_str}): {error}");
                    log(&msg);
                    errors.push(msg);
                }
            }
        }
    }

    if !errors.is_empty() {
        status.error = Some(errors.join(" "));
    }

    state.set_status(status.clone());
    if let Err(error) = app.emit(STATUS_CHANGED_EVENT, &status) {
        log(format!("could not emit shortcut status: {error}"));
    }

    let current = settings::current(app);
    tray::sync(app, &current);

    fn parse_optional_shortcut(
        label: &str,
        raw: &str,
        errors: &mut Vec<String>,
    ) -> Option<Shortcut> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return None;
        }
        match trimmed.parse::<Shortcut>() {
            Ok(shortcut) => Some(shortcut),
            Err(error) => {
                let msg = format!("Invalid {label} shortcut '{trimmed}': {error}");
                log(&msg);
                errors.push(msg);
                None
            }
        }
    }
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn sync_blocking(app: &AppHandle, _enabled: bool, _pause_str: &str, _hud_str: &str) {
    let status = ShortcutStatus::default();
    app.state::<ShortcutsState>().set_status(status.clone());
    let _ = app.emit(STATUS_CHANGED_EVENT, &status);
}

#[tauri::command]
pub(crate) fn get_shortcut_status(state: State<'_, ShortcutsState>) -> ShortcutStatus {
    state.status()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_default_empty_and_invalid_shortcuts() {
        assert_eq!(
            validate_shortcut(DEFAULT_SHORTCUT_TOGGLE_PAUSE).unwrap(),
            DEFAULT_SHORTCUT_TOGGLE_PAUSE
        );
        assert_eq!(
            validate_shortcut(DEFAULT_SHORTCUT_TOGGLE_HUD).unwrap(),
            DEFAULT_SHORTCUT_TOGGLE_HUD
        );
        // Empty string disables a single shortcut cleanly.
        assert_eq!(validate_shortcut("   ").unwrap(), "");

        // Invalid syntax and control characters are rejected.
        assert!(validate_shortcut("NotARealModifier+Z").is_err());
        assert!(validate_shortcut("CommandOrControl+\x07P").is_err());
        assert!(validate_shortcut(&"A+".repeat(40)).is_err());
    }

    #[test]
    fn sanitizes_corrupt_stored_shortcut_to_default() {
        assert_eq!(
            sanitize_stored_shortcut("BadShortcut+++".to_string(), DEFAULT_SHORTCUT_TOGGLE_PAUSE),
            DEFAULT_SHORTCUT_TOGGLE_PAUSE
        );
        assert_eq!(
            sanitize_stored_shortcut(String::new(), DEFAULT_SHORTCUT_TOGGLE_PAUSE),
            ""
        );
    }

    #[test]
    fn shortcut_status_serializes_as_camel_case() {
        let status = ShortcutStatus {
            pause_registered: true,
            hud_registered: false,
            error: Some("Shortcut already in use".into()),
        };
        assert_eq!(
            serde_json::to_value(status).unwrap(),
            serde_json::json!({
                "pauseRegistered": true,
                "hudRegistered": false,
                "error": "Shortcut already in use"
            })
        );
    }
}
