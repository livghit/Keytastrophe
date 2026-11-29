//! Menu bar icon on macOS, system tray icon on Windows and Linux.

use tauri::{
    AppHandle, Manager, Wry,
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
};

use crate::{
    keystroke::log,
    settings::{self, Settings},
    windows,
};

const TOGGLE_WINDOW: &str = "toggle-window";
const TOGGLE_PAUSE: &str = "toggle-pause";
const OPEN_SETTINGS: &str = "open-settings";
const QUIT: &str = "quit";

/// Menu items whose text follows the current settings.
struct TrayMenu {
    toggle_window: MenuItem<Wry>,
    toggle_pause: MenuItem<Wry>,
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

    let menu = Menu::with_items(
        app,
        &[
            &toggle_window,
            &toggle_pause,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, OPEN_SETTINGS, "Settings…", true, Some("CmdOrCtrl+,"))?,
            &PredefinedMenuItem::separator(app)?,
            &MenuItem::with_id(app, QUIT, "Quit Keytastrophe", true, Some("CmdOrCtrl+Q"))?,
        ],
    )?;

    let builder = TrayIconBuilder::with_id("main")
        .tooltip("Keytastrophe")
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
    });
    Ok(())
}

/// Updates menu item text after a setting changed anywhere in the app.
pub(crate) fn sync(app: &AppHandle, settings: &Settings) {
    let Some(menu) = app.try_state::<TrayMenu>() else {
        return;
    };

    let results = [
        menu.toggle_window
            .set_text(window_text(settings.window_visible)),
        menu.toggle_pause.set_text(pause_text(settings.paused)),
    ];
    for error in results.into_iter().filter_map(Result::err) {
        log(format!("could not update the tray menu: {error}"));
    }
}

fn on_menu_event(app: &AppHandle, event: MenuEvent) {
    let current = settings::current(app);

    match event.id().as_ref() {
        TOGGLE_WINDOW => {
            if let Err(error) = settings::show_window(app, !current.window_visible) {
                log(format!("could not toggle the window: {error}"));
            }
        }
        TOGGLE_PAUSE => {
            settings::pause(app, !current.paused);
        }
        OPEN_SETTINGS => windows::open_settings(app),
        QUIT => app.exit(0),
        _ => {}
    }
}

fn window_text(visible: bool) -> &'static str {
    if visible {
        "Hide Window"
    } else {
        "Show Window"
    }
}

fn pause_text(paused: bool) -> &'static str {
    if paused {
        "Resume Capture"
    } else {
        "Pause Capture"
    }
}
