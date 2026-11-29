//! Windows and Linux listener backed by `rdev`.
//!
//! This backend has not been tested on real Windows or Linux hardware yet.

use std::io;

use rdev::{EventType, listen};
use tauri::AppHandle;

use crate::keystroke::{forward_key, report_error};

pub(crate) fn spawn(app: AppHandle) -> io::Result<()> {
    super::spawn_thread(move || listen_loop(app))
}

fn listen_loop(app: AppHandle) {
    let app_for_events = app.clone();

    let result = listen(move |event| {
        if !matches!(event.event_type, EventType::KeyPress(_)) {
            return;
        }

        let Some(name) = event.name else {
            return;
        };

        if !name.is_empty() {
            forward_key(&app_for_events, name);
        }
    });

    if let Err(error) = result {
        report_error(&app, format!("Keystroke listener failed: {error:?}"));
    }
}
