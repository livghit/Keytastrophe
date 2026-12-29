//! Keystroke stream state and the Tauri command that starts it.

use std::{
    io,
    sync::{
        Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
};

use serde::Serialize;
use tauri::{AppHandle, Manager, ipc::Channel};

use crate::listener;

const LOG_PREFIX: &str = "[keytastrophe]";

/// Messages streamed from Rust to the frontend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "data", rename_all = "camelCase")]
pub(crate) enum KeystrokeStreamEvent {
    Key(String),
    Error(String),
}

/// Shared listener state for the application.
#[derive(Default)]
pub(crate) struct KeystrokeState {
    /// Channel for the current web view. Replaced when the frontend reconnects.
    channel: Mutex<Option<Channel<KeystrokeStreamEvent>>>,
    /// OS listeners run forever, so start at most one.
    listener_started: AtomicBool,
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

pub(crate) fn forward_key(app: &AppHandle, key: String) {
    if key.is_empty() {
        return;
    }

    // Paused keys are dropped here so they never reach a web view.
    if crate::settings::is_paused(app) {
        return;
    }

    app.state::<KeystrokeState>()
        .send(KeystrokeStreamEvent::Key(key));
}

pub(crate) fn report_error(app: &AppHandle, message: impl Into<String>) {
    let message = message.into();
    log(&message);

    let state = app.state::<KeystrokeState>();
    // Release before sending the error so an immediate frontend retry always
    // sees the listener as stopped and spawns a fresh one.
    state.release_listener();
    state.send(KeystrokeStreamEvent::Error(message));
}

#[tauri::command]
pub(crate) fn start_keystroke_stream(
    app: AppHandle,
    channel: Channel<KeystrokeStreamEvent>,
) -> Result<(), String> {
    let state = app.state::<KeystrokeState>();
    state.connect(channel);
    state.ensure_started(|| listener::spawn(app.clone()))
}

#[cfg(test)]
mod tests {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    use super::*;

    #[test]
    fn stream_events_serialize_with_camel_case_tags() {
        let key_json = serde_json::to_value(KeystrokeStreamEvent::Key("Command".into())).unwrap();
        assert_eq!(
            key_json,
            serde_json::json!({ "kind": "key", "data": "Command" })
        );

        let err_json = serde_json::to_value(KeystrokeStreamEvent::Error("denied".into())).unwrap();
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
        state.send(KeystrokeStreamEvent::Key("a".into()));
    }
}
