//! Keystroke stream state and the Tauri command that starts it.

use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};

use serde::Serialize;
use tauri::{AppHandle, Manager, ipc::Channel};

use crate::listener;

const LOG_PREFIX: &str = "[keytastrophe]";

/// Messages streamed from Rust to the frontend.
#[derive(Serialize)]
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
    fn connect(&self, channel: Channel<KeystrokeStreamEvent>) -> Result<(), String> {
        *self.channel.lock().map_err(|error| error.to_string())? = Some(channel);
        Ok(())
    }

    fn send(&self, event: KeystrokeStreamEvent) {
        // Clone the channel so the lock is not held while talking to the web view.
        let channel = match self.channel.lock() {
            Ok(channel) => channel.clone(),
            Err(_) => return,
        };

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
}

pub(crate) fn log(message: impl std::fmt::Display) {
    eprintln!("{LOG_PREFIX} {message}");
}

pub(crate) fn forward_key(app: &AppHandle, key: String) {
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
    state.send(KeystrokeStreamEvent::Error(message));
    state.release_listener();
}

#[tauri::command]
pub(crate) fn start_keystroke_stream(
    app: AppHandle,
    channel: Channel<KeystrokeStreamEvent>,
) -> Result<(), String> {
    let state = app.state::<KeystrokeState>();
    state.connect(channel)?;

    // Already listening: only the channel needed to be replaced.
    if !state.claim_listener() {
        return Ok(());
    }

    if let Err(error) = listener::spawn(app.clone()) {
        state.release_listener();
        return Err(format!("Could not spawn the keystroke listener: {error}"));
    }

    Ok(())
}
