mod keystroke;
mod listener;
mod permissions;
mod settings;
mod shortcuts;
mod themes;
mod tray;
mod windows;

use tauri::{AppHandle, Manager, Theme, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;

#[tauri::command]
fn relaunch_app(app: AppHandle) {
    app.restart();
}

fn handle_reopen_or_second_instance(app: &AppHandle) {
    let current = settings::current(app);
    if !current.window_visible {
        if let Err(error) = settings::show_window(app, true) {
            keystroke::log(format!("could not show HUD on reopen: {error}"));
        }
    } else {
        windows::open_settings(app, None);
    }
}

pub fn run() {
    let builder = tauri::Builder::default();

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    let builder = builder
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            handle_reopen_or_second_instance(app);
        }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build());

    let app = builder
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .macos_launcher(MacosLauncher::LaunchAgent)
                .app_name("Keytastrophe")
                .build(),
        )
        .manage(keystroke::KeystrokeState::default())
        .manage(shortcuts::ShortcutsState::default())
        .invoke_handler(tauri::generate_handler![
            keystroke::start_keystroke_stream,
            keystroke::retry_keystroke_stream,
            keystroke::get_secure_input_state,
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
            permissions::open_external_url,
            shortcuts::get_shortcut_status,
            relaunch_app,
        ])
        .setup(|app| {
            // Live in the menu bar only: no Dock icon and no app switcher entry.
            // Info.plist also sets LSUIElement=true to prevent launch-time Dock bounce.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let handle = app.handle();
            app.manage(settings::SettingsState::load(handle));
            let initial = settings::current(handle);
            let saved_position = settings::saved_hud_position(handle);

            tray::create(handle)?;
            themes::start_themes_watcher(handle.clone());
            listener::start_secure_input_monitor(handle.clone());
            shortcuts::sync(handle, &initial);

            // The HUD starts hidden so it can be sized, placed, and styled before appearing.
            let hud = windows::hud(handle)?;
            #[cfg(target_os = "macos")]
            {
                let _ = hud.set_background_color(Some(tauri::window::Color(0, 0, 0, 0)));
                windows::configure_macos_hud_window(&hud);
                windows::install_macos_system_observers(handle.clone());
            }

            if let Err(error) = windows::place_hud(
                &hud,
                initial.key_count,
                initial.hud_size,
                initial.hud_position,
                saved_position,
            ) {
                keystroke::log(format!("could not position the window: {error}"));
            }

            // Apply persisted theme surface mode BEFORE showing the HUD so
            // translucent/solid themes never flash native glass or shadow on launch.
            let system_appearance = hud.theme().unwrap_or(Theme::Dark);
            let (surface_mode, radius, appearance) =
                themes::resolve_initial_hud_surface(handle, &initial, system_appearance);
            if let Err(error) =
                windows::apply_hud_surface_mode(&hud, surface_mode, radius, appearance)
            {
                keystroke::log(format!("could not apply initial HUD surface mode: {error}"));
            }

            if initial.click_through
                && !keystroke::is_in_error(handle)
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
                // Persist user-dragged coordinates while ignoring programmatic
                // and display-reconfiguration / wake moves.
                WindowEvent::Moved(position)
                    if !windows::is_programmatic_move() && window.is_visible().unwrap_or(false) =>
                {
                    let scale = window.scale_factor().unwrap_or(1.0);
                    let saved = windows::event_position_to_saved(*position, scale);
                    settings::save_hud_position(window.app_handle(), saved.x, saved.y);
                }
                _ => {}
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|app_handle, event| {
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Reopen { .. } = event {
            handle_reopen_or_second_instance(app_handle);
        }

        #[cfg(not(target_os = "macos"))]
        let _ = (app_handle, event);
    });
}
