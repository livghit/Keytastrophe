//! Platform-specific global keyboard listeners.

use std::io;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(any(target_os = "windows", target_os = "linux", test))]
mod rdev_backend;

#[cfg(target_os = "macos")]
pub(crate) use macos::spawn;
#[cfg(any(target_os = "windows", target_os = "linux"))]
pub(crate) use rdev_backend::spawn;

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
