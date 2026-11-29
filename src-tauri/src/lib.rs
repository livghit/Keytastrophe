mod keystroke;
mod listener;
mod settings;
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
            settings::set_key_count,
            settings::set_window_visible,
            settings::set_paused,
            settings::reset_window_position,
        ])
        .setup(|app| {
            // Live in the menu bar only: no Dock icon and no app switcher entry.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let handle = app.handle();
            let settings = settings::SettingsState::load(handle);
            let key_count = settings.get().key_count;
            app.manage(settings);
            tray::create(handle)?;

            // The window starts hidden so it can be sized and placed before it appears.
            let hud = windows::hud(handle)?;
            if let Err(error) = windows::place_hud(&hud, key_count) {
                keystroke::log(format!("could not position the window: {error}"));
            }
            hud.show()?;
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the floating window (for example with ⌘W) only hides it;
            // the app keeps running in the menu bar.
            if window.label() == windows::HUD_LABEL
                && let WindowEvent::CloseRequested { api, .. } = event
            {
                api.prevent_close();
                if let Err(error) = settings::show_window(window.app_handle(), false) {
                    keystroke::log(format!("could not hide the window: {error}"));
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
