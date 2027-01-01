//! Menu bar icon on macOS, system tray icon on Windows and Linux.

use tauri::{
    AppHandle, Manager, Wry,
    menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
};

use crate::{
    keystroke::{self, log},
    permissions,
    settings::{self, Settings},
    themes, windows,
};

const TRAY_ID: &str = "main";
const PERMISSION_STATUS: &str = "permission-status";
const TOGGLE_WINDOW: &str = "toggle-window";
const TOGGLE_PAUSE: &str = "toggle-pause";
const TOGGLE_LOCK: &str = "toggle-lock";
const RESET_POSITION: &str = "reset-position";
const OPEN_SETTINGS: &str = "open-settings";
const OPEN_THEMES_FOLDER: &str = "open-themes-folder";
const QUIT: &str = "quit";

/// Menu items whose labels, accelerators, or checked states mirror live state.
struct TrayMenu {
    permission_status: MenuItem<Wry>,
    toggle_window: MenuItem<Wry>,
    toggle_pause: MenuItem<Wry>,
    toggle_lock: CheckMenuItem<Wry>,
}

fn needs_permission_attention(app: &AppHandle) -> bool {
    if keystroke::is_in_error(app) {
        return true;
    }

    #[cfg(target_os = "macos")]
    {
        !permissions::check_permissions().input_monitoring
    }

    #[cfg(not(target_os = "macos"))]
    {
        permissions::is_wayland_session()
    }
}

fn menu_accelerator(enabled: bool, shortcut: &str) -> Option<&str> {
    if !enabled {
        return None;
    }
    let trimmed = shortcut.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

pub(crate) fn create(app: &AppHandle) -> tauri::Result<()> {
    let current = settings::current(app);
    let perm_attention = needs_permission_attention(app);

    let permission_status = MenuItem::with_id(
        app,
        PERMISSION_STATUS,
        permission_item_text(perm_attention),
        perm_attention,
        None::<&str>,
    )?;
    let toggle_window = MenuItem::with_id(
        app,
        TOGGLE_WINDOW,
        window_text(current.window_visible),
        true,
        menu_accelerator(
            current.global_shortcuts_enabled,
            &current.shortcut_toggle_hud,
        ),
    )?;
    let toggle_pause = MenuItem::with_id(
        app,
        TOGGLE_PAUSE,
        pause_text(current.paused),
        true,
        menu_accelerator(
            current.global_shortcuts_enabled,
            &current.shortcut_toggle_pause,
        ),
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
            &permission_status,
            &PredefinedMenuItem::separator(app)?,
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
        .tooltip(tooltip_text(&current, perm_attention))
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
        permission_status,
        toggle_window,
        toggle_pause,
        toggle_lock,
    });
    Ok(())
}

/// Updates menu items, shortcut accelerators, and tray tooltip after state changes.
pub(crate) fn sync(app: &AppHandle, settings: &Settings) {
    let perm_attention = needs_permission_attention(app);

    if let Some(menu) = app.try_state::<TrayMenu>() {
        let hud_accel = menu_accelerator(
            settings.global_shortcuts_enabled,
            &settings.shortcut_toggle_hud,
        );
        let pause_accel = menu_accelerator(
            settings.global_shortcuts_enabled,
            &settings.shortcut_toggle_pause,
        );

        let results = [
            menu.permission_status
                .set_text(permission_item_text(perm_attention)),
            menu.permission_status.set_enabled(perm_attention),
            menu.toggle_window
                .set_text(window_text(settings.window_visible)),
            menu.toggle_window.set_accelerator(hud_accel),
            menu.toggle_pause.set_text(pause_text(settings.paused)),
            menu.toggle_pause.set_accelerator(pause_accel),
            menu.toggle_lock.set_checked(settings.click_through),
        ];
        for error in results.into_iter().filter_map(Result::err) {
            log(format!("could not update the tray menu: {error}"));
        }
    }

    if let Some(tray) = app.tray_by_id(TRAY_ID)
        && let Err(error) = tray.set_tooltip(Some(tooltip_text(settings, perm_attention)))
    {
        log(format!("could not update the tray tooltip: {error}"));
    }
}

fn on_menu_event(app: &AppHandle, event: MenuEvent) {
    let current = settings::current(app);

    match event.id().as_ref() {
        PERMISSION_STATUS => windows::open_settings(app, Some("general")),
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
        OPEN_SETTINGS => windows::open_settings(app, None),
        OPEN_THEMES_FOLDER => {
            if let Err(error) = themes::open_themes_folder_in_os(app) {
                log(format!("could not open themes folder: {error}"));
            }
        }
        QUIT => app.exit(0),
        _ => {}
    }
}

fn permission_item_text(needs_attention: bool) -> &'static str {
    if needs_attention {
        "Permissions Required — Open Settings…"
    } else {
        "Capture Status: Ready"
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

fn tooltip_text(settings: &Settings, perm_attention: bool) -> &'static str {
    if perm_attention {
        return "Keytastrophe (Permissions Required)";
    }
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
        assert_eq!(permission_item_text(false), "Capture Status: Ready");
        assert_eq!(
            permission_item_text(true),
            "Permissions Required — Open Settings…"
        );
    }

    #[test]
    fn tray_tooltip_reflects_permission_pause_and_lock_state() {
        let mut settings = Settings::default();
        assert_eq!(tooltip_text(&settings, false), "Keytastrophe");
        assert_eq!(
            tooltip_text(&settings, true),
            "Keytastrophe (Permissions Required)"
        );

        settings.paused = true;
        assert_eq!(tooltip_text(&settings, false), "Keytastrophe (Paused)");

        settings.click_through = true;
        assert_eq!(
            tooltip_text(&settings, false),
            "Keytastrophe (Paused, Locked)"
        );

        settings.paused = false;
        assert_eq!(tooltip_text(&settings, false), "Keytastrophe (Locked)");
    }

    #[test]
    fn menu_accelerator_respects_enabled_flag_and_empty_string() {
        assert_eq!(
            menu_accelerator(true, "CommandOrControl+Alt+Shift+P"),
            Some("CommandOrControl+Alt+Shift+P")
        );
        assert_eq!(
            menu_accelerator(false, "CommandOrControl+Alt+Shift+P"),
            None
        );
        assert_eq!(menu_accelerator(true, "   "), None);
    }
}
