//! User settings shared by the menu bar icon, the floating window, and the
//! settings window.
//!
//! Rust owns the state. Every change updates the tray menu and is broadcast to
//! all windows as a `settings-changed` event, so each surface stays in sync no
//! matter where the change came from.

use std::{
    fs, io,
    path::PathBuf,
    sync::{Mutex, MutexGuard, PoisonError},
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::{keystroke::log, tray, windows};

const MIN_KEY_COUNT: u8 = 3;
const MAX_KEY_COUNT: u8 = 10;
const DEFAULT_KEY_COUNT: u8 = 5;

const CHANGED_EVENT: &str = "settings-changed";
const FILE_NAME: &str = "settings.json";

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Settings {
    /// How many recent keys the floating window shows.
    pub(crate) key_count: u8,
    pub(crate) window_visible: bool,
    /// While paused, keystrokes are dropped before they reach any window.
    pub(crate) paused: bool,
}

/// The part of [`Settings`] that is saved between launches. Capture always
/// starts unpaused with the window showing, so the app never looks broken.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct StoredSettings {
    key_count: u8,
}

impl Default for StoredSettings {
    fn default() -> Self {
        Self {
            key_count: DEFAULT_KEY_COUNT,
        }
    }
}

pub(crate) struct SettingsState(Mutex<Settings>);

impl SettingsState {
    pub(crate) fn load(app: &AppHandle) -> Self {
        let stored = read_stored(app).unwrap_or_default();
        Self(Mutex::new(Settings {
            key_count: stored.key_count.clamp(MIN_KEY_COUNT, MAX_KEY_COUNT),
            window_visible: true,
            paused: false,
        }))
    }

    pub(crate) fn get(&self) -> Settings {
        *self.lock()
    }

    fn lock(&self) -> MutexGuard<'_, Settings> {
        // Settings are plain values, so a panic mid-update cannot corrupt them.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub(crate) fn current(app: &AppHandle) -> Settings {
    app.state::<SettingsState>().get()
}

pub(crate) fn is_paused(app: &AppHandle) -> bool {
    app.try_state::<SettingsState>()
        .is_some_and(|state| state.get().paused)
}

pub(crate) fn show_window(app: &AppHandle, visible: bool) -> tauri::Result<Settings> {
    windows::set_hud_visible(app, visible)?;
    Ok(update(app, |settings| settings.window_visible = visible))
}

pub(crate) fn pause(app: &AppHandle, paused: bool) -> Settings {
    update(app, |settings| settings.paused = paused)
}

/// Applies a change, then brings the tray menu and every window up to date.
fn update(app: &AppHandle, change: impl FnOnce(&mut Settings)) -> Settings {
    let settings = {
        let state = app.state::<SettingsState>();
        let mut settings = state.lock();
        change(&mut settings);
        *settings
    };

    tray::sync(app, &settings);
    if let Err(error) = app.emit(CHANGED_EVENT, settings) {
        log(format!("could not broadcast settings: {error}"));
    }

    settings
}

fn settings_path(app: &AppHandle) -> Option<PathBuf> {
    match app.path().app_config_dir() {
        Ok(dir) => Some(dir.join(FILE_NAME)),
        Err(error) => {
            log(format!("could not find the settings folder: {error}"));
            None
        }
    }
}

fn read_stored(app: &AppHandle) -> Option<StoredSettings> {
    let path = settings_path(app)?;
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return None,
        Err(error) => {
            log(format!("could not read {}: {error}", path.display()));
            return None;
        }
    };

    serde_json::from_slice(&bytes)
        .map_err(|error| log(format!("ignoring invalid {}: {error}", path.display())))
        .ok()
}

fn save(app: &AppHandle, settings: &Settings) {
    let Some(path) = settings_path(app) else {
        return;
    };
    let stored = StoredSettings {
        key_count: settings.key_count,
    };

    let result = path
        .parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| serde_json::to_vec_pretty(&stored).map_err(io::Error::other))
        .and_then(|json| fs::write(&path, json));

    if let Err(error) = result {
        log(format!("could not save {}: {error}", path.display()));
    }
}

#[tauri::command]
pub(crate) fn get_settings(state: State<'_, SettingsState>) -> Settings {
    state.get()
}

#[tauri::command]
pub(crate) fn set_key_count(app: AppHandle, count: u8) -> Result<Settings, String> {
    let count = count.clamp(MIN_KEY_COUNT, MAX_KEY_COUNT);
    let window = windows::hud(&app).map_err(|error| error.to_string())?;
    windows::resize_hud(&window, count).map_err(|error| error.to_string())?;

    let settings = update(&app, |settings| settings.key_count = count);
    save(&app, &settings);
    Ok(settings)
}

#[tauri::command]
pub(crate) fn set_window_visible(app: AppHandle, visible: bool) -> Result<Settings, String> {
    show_window(&app, visible).map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) fn set_paused(app: AppHandle, paused: bool) -> Settings {
    pause(&app, paused)
}

#[tauri::command]
pub(crate) fn reset_window_position(app: AppHandle) -> Result<(), String> {
    let window = windows::hud(&app).map_err(|error| error.to_string())?;
    windows::place_hud(&window, current(&app).key_count).map_err(|error| error.to_string())
}
