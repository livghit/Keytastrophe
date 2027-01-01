//! Platform-specific global keyboard listeners.

use std::io;

#[cfg(not(target_os = "macos"))]
use tauri::AppHandle;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(any(target_os = "windows", target_os = "linux", test))]
mod rdev_backend;

#[cfg(target_os = "macos")]
pub(crate) use macos::{
    is_secure_input_enabled, on_system_wake, spawn, start_secure_input_monitor,
};
#[cfg(any(target_os = "windows", target_os = "linux"))]
pub(crate) use rdev_backend::spawn;

#[cfg(not(target_os = "macos"))]
pub(crate) fn is_secure_input_enabled() -> bool {
    false
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn start_secure_input_monitor(_app: AppHandle) {}

#[cfg(not(target_os = "macos"))]
#[allow(dead_code)]
pub(crate) fn on_system_wake(_app: &AppHandle) {}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
compile_error!("Keytastrophe currently supports macOS, Windows, and Linux only.");

/// Runs the blocking listener on its own OS thread.
pub(super) fn spawn_thread(run: impl FnOnce() + Send + 'static) -> io::Result<()> {
    std::thread::Builder::new()
        .name("keystroke-listener".into())
        // The listener lives for the whole app, so the handle is detached.
        .spawn(run)
        .map(|_handle| ())
}
