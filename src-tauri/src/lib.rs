mod keystroke;
mod listener;
mod permissions;
mod settings;
mod themes;
mod tray;
mod windows;

use tauri::{Manager, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .manage(keystroke::KeystrokeState::default())
        .invoke_handler(tauri::generate_handler![
            keystroke::start_keystroke_stream,
            settings::get_settings,
            settings::update_settings,
            settings::reset_window_position,
            settings::reset_settings,
            windows::open_settings_window,
            windows::set_hud_surface_mode,
            themes::list_custom_themes,
            themes::save_custom_theme,
            themes::delete_custom_theme,
            themes::open_themes_folder,
            permissions::check_permissions,
            permissions::request_permissions,
            permissions::open_permission_settings,
        ])
        .setup(|app| {
            // Live in the menu bar only: no Dock icon and no app switcher entry.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let handle = app.handle();
            app.manage(settings::SettingsState::load(handle));
            let initial = settings::current(handle);
            let saved_position = settings::saved_hud_position(handle);

            tray::create(handle)?;
            themes::start_themes_watcher(handle.clone());

            // The HUD starts hidden so it can be sized and placed before it appears.
            let hud = windows::hud(handle)?;
            #[cfg(target_os = "macos")]
            let _ = hud.set_background_color(Some(tauri::window::Color(0, 0, 0, 0)));
            if let Err(error) = windows::place_hud(
                &hud,
                initial.key_count,
                initial.hud_size,
                initial.hud_position,
                saved_position,
            ) {
                keystroke::log(format!("could not position the window: {error}"));
            }

            if initial.click_through
                && let Err(error) = windows::apply_hud_click_through(handle, true)
            {
                keystroke::log(format!("could not enable HUD click-through: {error}"));
            }

            if initial.window_visible {
                hud.show()?;
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != windows::HUD_LABEL {
                return;
            }

            match event {
                // Closing the floating window (for example with ⌘W) only hides it;
                // the app keeps running in the menu bar.
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    if let Err(error) = settings::show_window(window.app_handle(), false) {
                        keystroke::log(format!("could not hide the window: {error}"));
                    }
                }
                // Persist user-dragged logical coordinates while ignoring programmatic moves.
                WindowEvent::Moved(position)
                    if !windows::is_programmatic_move() && window.is_visible().unwrap_or(false) =>
                {
                    let scale = window.scale_factor().unwrap_or(1.0);
                    let logical = windows::physical_to_logical_position(*position, scale);
                    settings::save_hud_position(window.app_handle(), logical.x, logical.y);
                }
                _ => {}
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
