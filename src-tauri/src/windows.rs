//! The floating keystroke window and the settings window.

use tauri::{
    AppHandle, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

use crate::keystroke::log;

/// Label of the floating window, as declared in `tauri.conf.json`.
pub(crate) const HUD_LABEL: &str = "main";
const SETTINGS_LABEL: &str = "settings";

/// Height of the floating window, in points.
const HUD_HEIGHT: f64 = 76.0;
/// Gap between the floating window and the bottom of the screen, in points.
const BOTTOM_MARGIN: f64 = 96.0;
/// The settings page sizes the window's height to fit its content.
const SETTINGS_WIDTH: f64 = 440.0;

/// Width that fits `key_count` keycaps. Mirrors the metrics in `HudWindow.vue`.
fn hud_width(key_count: u8) -> f64 {
    const INSET: f64 = 14.0;
    const KEYCAP: f64 = 48.0;
    const GAP: f64 = 8.0;
    // Breathing room for wider keys such as space.
    const SLACK: f64 = 36.0;

    let keys = f64::from(key_count);
    2.0 * INSET + keys * KEYCAP + (keys - 1.0) * GAP + SLACK
}

pub(crate) fn hud(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    app.get_webview_window(HUD_LABEL)
        .ok_or(tauri::Error::WindowNotFound)
}

pub(crate) fn set_hud_visible(app: &AppHandle, visible: bool) -> tauri::Result<()> {
    let window = hud(app)?;
    if visible {
        window.show()
    } else {
        window.hide()
    }
}

/// Sizes the floating window for `key_count` keys and parks it just above the
/// bottom center of the screen, where keystroke overlays usually live.
pub(crate) fn place_hud(window: &WebviewWindow, key_count: u8) -> tauri::Result<()> {
    window.set_size(LogicalSize::new(hud_width(key_count), HUD_HEIGHT))?;

    let monitor = match window.current_monitor()? {
        Some(monitor) => Some(monitor),
        None => window.primary_monitor()?,
    };
    let Some(monitor) = monitor else {
        return Ok(());
    };

    let scale = monitor.scale_factor();
    let width = (hud_width(key_count) * scale).round() as i32;
    let height = (HUD_HEIGHT * scale).round() as i32;
    let margin = (BOTTOM_MARGIN * scale).round() as i32;
    let area = monitor.work_area();

    let x = area.position.x + (area.size.width as i32 - width) / 2;
    let y = area.position.y + area.size.height as i32 - height - margin;
    window.set_position(PhysicalPosition::new(x, y))
}

/// Resizes the floating window for a new key count, growing or shrinking
/// around its current center so it stays where the user put it.
pub(crate) fn resize_hud(window: &WebviewWindow, key_count: u8) -> tauri::Result<()> {
    let position = window.outer_position()?;
    let center = position.x + window.outer_size()?.width as i32 / 2;
    let width = (hud_width(key_count) * window.scale_factor()?).round() as i32;

    window.set_size(LogicalSize::new(hud_width(key_count), HUD_HEIGHT))?;
    window.set_position(PhysicalPosition::new(center - width / 2, position.y))
}

/// Focuses the settings window, creating it on first use.
pub(crate) fn open_settings(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(SETTINGS_LABEL) {
        let result = window
            .unminimize()
            .and_then(|()| window.show())
            .and_then(|()| window.set_focus());
        if let Err(error) = result {
            log(format!("could not focus the settings window: {error}"));
        }
        return;
    }

    let app = app.clone();
    // Building a window from a menu handler deadlocks on Windows, so build it
    // off the main thread.
    tauri::async_runtime::spawn(async move {
        let result = WebviewWindowBuilder::new(&app, SETTINGS_LABEL, WebviewUrl::default())
            .title("Keytastrophe Settings")
            .inner_size(SETTINGS_WIDTH, 320.0)
            .resizable(false)
            .maximizable(false)
            .minimizable(false)
            .center()
            // The page fits the window to its content, then shows it.
            .visible(false)
            .build();

        if let Err(error) = result {
            log(format!("could not open the settings window: {error}"));
        }
    });
}
