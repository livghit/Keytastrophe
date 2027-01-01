//! Keystroke stream state, Secure Event Input notifications, and Tauri commands.

use std::{
    io,
    sync::{
        Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, ipc::Channel};

use crate::{listener, settings, tray, windows};

const LOG_PREFIX: &str = "[keytastrophe]";
pub(crate) const RETRY_REQUESTED_EVENT: &str = "keystroke:retry-requested";
pub(crate) const SECURE_INPUT_EVENT: &str = "keystroke:secure-input";

/// Messages streamed from Rust to the frontend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum KeystrokeStreamEvent {
    Key {
        data: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        modifiers: Vec<String>,
    },
    Error {
        data: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SecureInputPayload {
    pub(crate) active: bool,
}

/// Shared listener state for the application.
#[derive(Default)]
pub(crate) struct KeystrokeState {
    /// Channel for the current web view. Replaced when the frontend reconnects.
    channel: Mutex<Option<Channel<KeystrokeStreamEvent>>>,
    /// OS listeners run forever, so start at most one.
    listener_started: AtomicBool,
    /// Tracks whether the listener currently failed (e.g. missing permissions).
    in_error: AtomicBool,
    /// Last observed macOS Secure Event Input state.
    secure_input_active: AtomicBool,
}

impl KeystrokeState {
    fn lock_channel(&self) -> MutexGuard<'_, Option<Channel<KeystrokeStreamEvent>>> {
        self.channel.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn connect(&self, channel: Channel<KeystrokeStreamEvent>) {
        *self.lock_channel() = Some(channel);
    }

    fn send(&self, event: KeystrokeStreamEvent) {
        // Clone the channel so the lock is not held while talking to the web view.
        let channel = self.lock_channel().clone();

        if let Some(channel) = channel {
            // The web view may have gone away; there is nothing useful to do.
            let _ = channel.send(event);
        }
    }

    /// Returns `true` when the caller should start the listener.
    fn claim_listener(&self) -> bool {
        !self.listener_started.swap(true, Ordering::SeqCst)
    }

    fn release_listener(&self) {
        self.listener_started.store(false, Ordering::SeqCst);
    }

    pub(crate) fn is_in_error(&self) -> bool {
        self.in_error.load(Ordering::Acquire)
    }

    fn set_in_error(&self, value: bool) -> bool {
        self.in_error.swap(value, Ordering::AcqRel)
    }

    pub(crate) fn set_secure_input(&self, active: bool) -> bool {
        self.secure_input_active.swap(active, Ordering::AcqRel) != active
    }

    fn ensure_started(&self, spawn: impl FnOnce() -> io::Result<()>) -> Result<(), String> {
        // Already listening: only the channel needed to be replaced.
        if !self.claim_listener() {
            return Ok(());
        }

        if let Err(error) = spawn() {
            self.release_listener();
            return Err(format!("Could not spawn the keystroke listener: {error}"));
        }

        Ok(())
    }
}

pub(crate) fn log(message: impl std::fmt::Display) {
    eprintln!("{LOG_PREFIX} {message}");
}

pub(crate) fn is_in_error(app: &AppHandle) -> bool {
    app.try_state::<KeystrokeState>()
        .is_some_and(|state| state.is_in_error())
}

/// Called by platform listeners once the OS hook/tap is confirmed live.
pub(crate) fn mark_listening(app: &AppHandle) {
    let was_error = app
        .try_state::<KeystrokeState>()
        .is_some_and(|state| state.set_in_error(false));

    let current = settings::current(app);
    if current.click_through
        && let Err(error) = windows::apply_hud_click_through(app, true)
    {
        log(format!("could not restore HUD click-through: {error}"));
    }

    if was_error {
        tray::sync(app, &current);
    }
}

pub(crate) fn forward_key_with_modifiers(app: &AppHandle, key: String, modifiers: Vec<String>) {
    if key.is_empty() {
        return;
    }

    // Paused keys are dropped here so they never reach a web view.
    if settings::is_paused(app) {
        return;
    }

    app.state::<KeystrokeState>()
        .send(KeystrokeStreamEvent::Key {
            data: key,
            modifiers,
        });
}

#[allow(dead_code)]
pub(crate) fn forward_key(app: &AppHandle, key: String) {
    forward_key_with_modifiers(app, key, Vec::new());
}

pub(crate) fn report_error(app: &AppHandle, message: impl Into<String>) {
    let message = message.into();
    log(&message);

    // Ensure HUD Retry / Settings buttons remain clickable even when
    // click-through was persisted from a previous session.
    if let Err(error) = windows::apply_hud_click_through(app, false) {
        log(format!(
            "could not disable HUD click-through during error state: {error}"
        ));
    }

    let state = app.state::<KeystrokeState>();
    state.set_in_error(true);
    // Release before sending the error so an immediate frontend retry always
    // sees the listener as stopped and spawns a fresh one.
    state.release_listener();
    state.send(KeystrokeStreamEvent::Error { data: message });

    let current = settings::current(app);
    tray::sync(app, &current);
}

pub(crate) fn update_secure_input_state(app: &AppHandle, active: bool) {
    let changed = app
        .try_state::<KeystrokeState>()
        .is_some_and(|state| state.set_secure_input(active));
    if changed && let Err(error) = app.emit(SECURE_INPUT_EVENT, SecureInputPayload { active }) {
        log(format!("could not emit secure input state: {error}"));
    }
}

#[tauri::command]
pub(crate) fn start_keystroke_stream(
    app: AppHandle,
    channel: Channel<KeystrokeStreamEvent>,
) -> Result<(), String> {
    let state = app.state::<KeystrokeState>();
    state.connect(channel);

    let result = state.ensure_started(|| listener::spawn(app.clone()));
    if let Err(error) = result {
        let _ = windows::apply_hud_click_through(&app, false);
        state.set_in_error(true);
        tray::sync(&app, &settings::current(&app));
        return Err(error);
    }

    // If reconnecting to an already-healthy listener, ensure persisted click-through
    // state is restored.
    if !state.is_in_error() {
        let current = settings::current(&app);
        if current.click_through {
            let _ = windows::apply_hud_click_through(&app, true);
        }
    }

    Ok(())
}

#[tauri::command]
pub(crate) fn retry_keystroke_stream(app: AppHandle) -> Result<(), String> {
    app.emit_to(windows::HUD_LABEL, RETRY_REQUESTED_EVENT, ())
        .map_err(|error| format!("Could not request keystroke stream retry: {error}"))
}

#[tauri::command]
pub(crate) fn get_secure_input_state(app: AppHandle) -> bool {
    let active = listener::is_secure_input_enabled();
    if let Some(state) = app.try_state::<KeystrokeState>() {
        state.secure_input_active.store(active, Ordering::Release);
    }
    active
}

#[cfg(test)]
mod tests {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    use super::*;

    #[test]
    fn stream_events_serialize_with_camel_case_tags_and_optional_modifiers() {
        let standalone_json = serde_json::to_value(KeystrokeStreamEvent::Key {
            data: "Command".into(),
            modifiers: Vec::new(),
        })
        .unwrap();
        assert_eq!(
            standalone_json,
            serde_json::json!({ "kind": "key", "data": "Command" })
        );

        let chord_json = serde_json::to_value(KeystrokeStreamEvent::Key {
            data: "c".into(),
            modifiers: vec!["Command".into()],
        })
        .unwrap();
        assert_eq!(
            chord_json,
            serde_json::json!({ "kind": "key", "data": "c", "modifiers": ["Command"] })
        );

        let err_json = serde_json::to_value(KeystrokeStreamEvent::Error {
            data: "denied".into(),
        })
        .unwrap();
        assert_eq!(
            err_json,
            serde_json::json!({ "kind": "error", "data": "denied" })
        );
    }

    #[test]
    fn ensure_started_spawns_once_and_restarts_after_failure_or_release() {
        let state = KeystrokeState::default();
        let spawns = AtomicUsize::new(0);

        // Initial spawn failure releases the claim so retries work.
        let err = state
            .ensure_started(|| {
                spawns.fetch_add(1, Ordering::SeqCst);
                Err(io::Error::other("spawn failed"))
            })
            .unwrap_err();
        assert!(err.contains("spawn failed"));
        assert_eq!(spawns.load(Ordering::SeqCst), 1);

        // Retry succeeds and claims the listener.
        state
            .ensure_started(|| {
                spawns.fetch_add(1, Ordering::SeqCst);
                Ok(())
            })
            .unwrap();
        assert_eq!(spawns.load(Ordering::SeqCst), 2);

        // Subsequent reconnect while active does not spawn a duplicate thread.
        state
            .ensure_started(|| {
                spawns.fetch_add(1, Ordering::SeqCst);
                Ok(())
            })
            .unwrap();
        assert_eq!(spawns.load(Ordering::SeqCst), 2);

        // After an error releases the listener, reconnecting spawns again.
        state.release_listener();
        state
            .ensure_started(|| {
                spawns.fetch_add(1, Ordering::SeqCst);
                Ok(())
            })
            .unwrap();
        assert_eq!(spawns.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn secure_input_state_transitions_are_deduplicated() {
        let state = KeystrokeState::default();
        assert!(!state.set_secure_input(false));
        assert!(state.set_secure_input(true));
        assert!(!state.set_secure_input(true));
        assert!(state.set_secure_input(false));
    }

    #[test]
    fn channel_mutex_recovers_cleanly_after_poisoning() {
        let state = Arc::new(KeystrokeState::default());
        let state_for_panic = Arc::clone(&state);

        let handle = std::thread::spawn(move || {
            let _guard = state_for_panic.channel.lock().unwrap();
            panic!("simulated panic while holding channel lock");
        });
        assert!(handle.join().is_err());
        assert!(state.channel.is_poisoned());

        // Locking and sending after poisoning must not panic.
        assert!(state.lock_channel().is_none());
        state.send(KeystrokeStreamEvent::Key {
            data: "a".into(),
            modifiers: Vec::new(),
        });
    }
}
