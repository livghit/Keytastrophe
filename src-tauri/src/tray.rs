//! Menu bar icon on macOS, system tray icon on Windows and Linux.

use tauri::{
    AppHandle, Manager, Wry,
    menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
};

use crate::{
    keystroke::log,
    settings::{self, Settings},
    themes, windows,
};

const TRAY_ID: &str = "main";
const TOGGLE_WINDOW: &str = "toggle-window";
const TOGGLE_PAUSE: &str = "toggle-pause";
const TOGGLE_LOCK: &str = "toggle-lock";
const RESET_POSITION: &str = "reset-position";
const OPEN_SETTINGS: &str = "open-settings";
const OPEN_THEMES_FOLDER: &str = "open-themes-folder";
const QUIT: &str = "quit";

/// Menu items whose labels or checked states mirror the current settings.
struct TrayMenu {
    toggle_window: MenuItem<Wry>,
    toggle_pause: MenuItem<Wry>,
    toggle_lock: CheckMenuItem<Wry>,
}

pub(crate) fn create(app: &AppHandle) -> tauri::Result<()> {
    let current = settings::current(app);
    let toggle_window = MenuItem::with_id(
        app,
        TOGGLE_WINDOW,
        window_text(current.window_visible),
        true,
        None::<&str>,
    )?;
    let toggle_pause = MenuItem::with_id(
        app,
        TOGGLE_PAUSE,
        pause_text(current.paused),
        true,
        None::<&str>,
    )?;
    let toggle_lock = CheckMenuItem::with_id(
        app,
        TOGGLE_LOCK,
        "Lock HUD (Click-Through)",
        true,
        current.click_through,
        None::<&str>,
    )?;
    let reset_position = MenuItem::with_id(
        app,
        RESET_POSITION,
        "Reset HUD Position",
        true,
        None::<&str>,
    )?;
    let open_settings = MenuItem::with_id(app, OPEN_SETTINGS, "Settings…", true, None::<&str>)?;
    let open_themes_folder = MenuItem::with_id(
        app,
        OPEN_THEMES_FOLDER,
        "Open Themes Folder",
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, QUIT, "Quit Keytastrophe", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[
            &toggle_window,
            &toggle_pause,
            &toggle_lock,
            &PredefinedMenuItem::separator(app)?,
            &reset_position,
            &open_settings,
            &open_themes_folder,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;

    let builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip(tooltip_text(&current))
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(on_menu_event);

    // macOS tints template images to match the menu bar. Other platforms have
    // no such convention, so they get the colored app icon.
    #[cfg(target_os = "macos")]
    let builder = builder
        .icon(tauri::include_image!("icons/tray-template.png"))
        .icon_as_template(true);
    #[cfg(not(target_os = "macos"))]
    let builder = match app.default_window_icon() {
        Some(icon) => builder.icon(icon.clone()),
        None => builder,
    };

    builder.build(app)?;
    app.manage(TrayMenu {
        toggle_window,
        toggle_pause,
        toggle_lock,
    });
    Ok(())
}

/// Updates menu items and tray tooltip after a setting changed anywhere in the app.
pub(crate) fn sync(app: &AppHandle, settings: &Settings) {
    if let Some(menu) = app.try_state::<TrayMenu>() {
        let results = [
            menu.toggle_window
                .set_text(window_text(settings.window_visible)),
            menu.toggle_pause.set_text(pause_text(settings.paused)),
            menu.toggle_lock.set_checked(settings.click_through),
        ];
        for error in results.into_iter().filter_map(Result::err) {
            log(format!("could not update the tray menu: {error}"));
        }
    }

    if let Some(tray) = app.tray_by_id(TRAY_ID)
        && let Err(error) = tray.set_tooltip(Some(tooltip_text(settings)))
    {
        log(format!("could not update the tray tooltip: {error}"));
    }
}

fn on_menu_event(app: &AppHandle, event: MenuEvent) {
    let current = settings::current(app);

    match event.id().as_ref() {
        TOGGLE_WINDOW => {
            if let Err(error) = settings::show_window(app, !current.window_visible) {
                log(format!("could not toggle the HUD window: {error}"));
            }
        }
        TOGGLE_PAUSE => {
            settings::pause(app, !current.paused);
        }
        TOGGLE_LOCK => {
            if let Err(error) = settings::set_click_through(app, !current.click_through) {
                log(format!("could not toggle HUD click-through: {error}"));
            }
        }
        RESET_POSITION => {
            if let Err(error) = settings::reset_hud_position(app) {
                log(format!("could not reset HUD position: {error}"));
            }
        }
        OPEN_SETTINGS => windows::open_settings(app),
        OPEN_THEMES_FOLDER => {
            if let Err(error) = themes::open_themes_folder_in_os(app) {
                log(format!("could not open themes folder: {error}"));
            }
        }
        QUIT => app.exit(0),
        _ => {}
    }
}

fn window_text(visible: bool) -> &'static str {
    if visible { "Hide HUD" } else { "Show HUD" }
}

fn pause_text(paused: bool) -> &'static str {
    if paused {
        "Resume Capture"
    } else {
        "Pause Capture"
    }
}

fn tooltip_text(settings: &Settings) -> &'static str {
    match (settings.paused, settings.click_through) {
        (true, true) => "Keytastrophe (Paused, Locked)",
        (true, false) => "Keytastrophe (Paused)",
        (false, true) => "Keytastrophe (Locked)",
        (false, false) => "Keytastrophe",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_labels_reflect_runtime_state() {
        assert_eq!(window_text(true), "Hide HUD");
        assert_eq!(window_text(false), "Show HUD");
        assert_eq!(pause_text(false), "Pause Capture");
        assert_eq!(pause_text(true), "Resume Capture");
    }

    #[test]
    fn tray_tooltip_reflects_pause_and_lock_state() {
        let mut settings = Settings::default();
        assert_eq!(tooltip_text(&settings), "Keytastrophe");

        settings.paused = true;
        assert_eq!(tooltip_text(&settings), "Keytastrophe (Paused)");

        settings.click_through = true;
        assert_eq!(tooltip_text(&settings), "Keytastrophe (Paused, Locked)");

        settings.paused = false;
        assert_eq!(tooltip_text(&settings), "Keytastrophe (Locked)");
    }
}
