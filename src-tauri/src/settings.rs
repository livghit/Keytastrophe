//! User settings shared by the menu bar icon, the floating HUD window, and
//! the settings window.
//!
//! Rust owns the canonical state. Every mutation syncs the tray menu and
//! broadcasts `settings-changed` to all windows, while `paused` is mirrored
//! into an `AtomicBool` so the global keystroke listener reads it lock-free.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{
        Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::{keystroke::log, themes, tray, windows};

pub(crate) const MIN_KEY_COUNT: u8 = 3;
pub(crate) const MAX_KEY_COUNT: u8 = 10;
pub(crate) const DEFAULT_KEY_COUNT: u8 = 5;

pub(crate) const MIN_HUD_OPACITY: f64 = 0.4;
pub(crate) const MAX_HUD_OPACITY: f64 = 1.0;
pub(crate) const DEFAULT_HUD_OPACITY: f64 = 1.0;

pub(crate) const ALLOWED_AUTO_HIDE_MS: [u32; 5] = [0, 1500, 3000, 5000, 10000];
pub(crate) const DEFAULT_AUTO_HIDE_MS: u32 = 0;

pub(crate) const DEFAULT_THEME_ID: &str = "glass-dark";
pub(crate) const DEFAULT_LIGHT_THEME_ID: &str = "glass-light";
pub(crate) const DEFAULT_DARK_THEME_ID: &str = "glass-dark";

const CURRENT_SCHEMA_VERSION: u32 = 1;
const CHANGED_EVENT: &str = "settings-changed";
const FILE_NAME: &str = "settings.json";
const POSITION_SAVE_DEBOUNCE: Duration = Duration::from_millis(350);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum HudSize {
    Compact,
    #[default]
    Medium,
    Large,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum HudPositionPreset {
    #[default]
    BottomCenter,
    BottomLeft,
    BottomRight,
    TopCenter,
    TopLeft,
    TopRight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum KeyLabelStyle {
    #[default]
    Auto,
    Symbols,
    Text,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SavedPosition {
    pub(crate) x: i32,
    pub(crate) y: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Settings {
    pub(crate) window_visible: bool,
    /// While paused, keystrokes are dropped before they reach any window.
    pub(crate) paused: bool,
    pub(crate) show_on_startup: bool,
    /// How many recent keys the floating window shows.
    pub(crate) key_count: u8,
    pub(crate) hud_size: HudSize,
    pub(crate) hud_opacity: f64,
    pub(crate) hud_position: HudPositionPreset,
    pub(crate) click_through: bool,
    pub(crate) auto_hide_ms: u32,
    pub(crate) collapse_repeats: bool,
    pub(crate) show_modifiers: bool,
    pub(crate) key_label_style: KeyLabelStyle,
    pub(crate) theme_id: String,
    pub(crate) sync_theme_with_system: bool,
    pub(crate) light_theme_id: String,
    pub(crate) dark_theme_id: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            window_visible: true,
            paused: false,
            show_on_startup: true,
            key_count: DEFAULT_KEY_COUNT,
            hud_size: HudSize::Medium,
            hud_opacity: DEFAULT_HUD_OPACITY,
            hud_position: HudPositionPreset::BottomCenter,
            click_through: false,
            auto_hide_ms: DEFAULT_AUTO_HIDE_MS,
            collapse_repeats: true,
            show_modifiers: true,
            key_label_style: KeyLabelStyle::Auto,
            theme_id: DEFAULT_THEME_ID.to_string(),
            sync_theme_with_system: true,
            light_theme_id: DEFAULT_LIGHT_THEME_ID.to_string(),
            dark_theme_id: DEFAULT_DARK_THEME_ID.to_string(),
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct SettingsPatch {
    pub(crate) window_visible: Option<bool>,
    pub(crate) paused: Option<bool>,
    pub(crate) show_on_startup: Option<bool>,
    pub(crate) key_count: Option<u8>,
    pub(crate) hud_size: Option<HudSize>,
    pub(crate) hud_opacity: Option<f64>,
    pub(crate) hud_position: Option<HudPositionPreset>,
    pub(crate) click_through: Option<bool>,
    pub(crate) auto_hide_ms: Option<u32>,
    pub(crate) collapse_repeats: Option<bool>,
    pub(crate) show_modifiers: Option<bool>,
    pub(crate) key_label_style: Option<KeyLabelStyle>,
    pub(crate) theme_id: Option<String>,
    pub(crate) sync_theme_with_system: Option<bool>,
    pub(crate) light_theme_id: Option<String>,
    pub(crate) dark_theme_id: Option<String>,
}

/// Persisted subset of [`Settings`] written to `<app_config_dir>/settings.json`.
/// Runtime-only flags (`paused`, `windowVisible`) are intentionally excluded.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct StoredSettings {
    schema_version: u32,
    show_on_startup: bool,
    #[serde(alias = "key_count")]
    key_count: u8,
    hud_size: HudSize,
    hud_opacity: f64,
    hud_position: HudPositionPreset,
    click_through: bool,
    auto_hide_ms: u32,
    collapse_repeats: bool,
    show_modifiers: bool,
    key_label_style: KeyLabelStyle,
    theme_id: String,
    sync_theme_with_system: bool,
    light_theme_id: String,
    dark_theme_id: String,
    saved_position: Option<SavedPosition>,
}

impl Default for StoredSettings {
    fn default() -> Self {
        Self {
            schema_version: CURRENT_SCHEMA_VERSION,
            show_on_startup: true,
            key_count: DEFAULT_KEY_COUNT,
            hud_size: HudSize::Medium,
            hud_opacity: DEFAULT_HUD_OPACITY,
            hud_position: HudPositionPreset::BottomCenter,
            click_through: false,
            auto_hide_ms: DEFAULT_AUTO_HIDE_MS,
            collapse_repeats: true,
            show_modifiers: true,
            key_label_style: KeyLabelStyle::Auto,
            theme_id: DEFAULT_THEME_ID.to_string(),
            sync_theme_with_system: true,
            light_theme_id: DEFAULT_LIGHT_THEME_ID.to_string(),
            dark_theme_id: DEFAULT_DARK_THEME_ID.to_string(),
            saved_position: None,
        }
    }
}

impl StoredSettings {
    fn from_state(settings: &Settings, saved_position: Option<SavedPosition>) -> Self {
        Self {
            schema_version: CURRENT_SCHEMA_VERSION,
            show_on_startup: settings.show_on_startup,
            key_count: settings.key_count,
            hud_size: settings.hud_size,
            hud_opacity: settings.hud_opacity,
            hud_position: settings.hud_position,
            click_through: settings.click_through,
            auto_hide_ms: settings.auto_hide_ms,
            collapse_repeats: settings.collapse_repeats,
            show_modifiers: settings.show_modifiers,
            key_label_style: settings.key_label_style,
            theme_id: settings.theme_id.clone(),
            sync_theme_with_system: settings.sync_theme_with_system,
            light_theme_id: settings.light_theme_id.clone(),
            dark_theme_id: settings.dark_theme_id.clone(),
            saved_position,
        }
    }

    fn into_sanitized(self) -> (Settings, Option<SavedPosition>) {
        let settings = Settings {
            window_visible: self.show_on_startup,
            paused: false,
            show_on_startup: self.show_on_startup,
            key_count: self.key_count.clamp(MIN_KEY_COUNT, MAX_KEY_COUNT),
            hud_size: self.hud_size,
            hud_opacity: clamp_opacity(self.hud_opacity),
            hud_position: self.hud_position,
            click_through: self.click_through,
            auto_hide_ms: normalize_auto_hide_ms(self.auto_hide_ms),
            collapse_repeats: self.collapse_repeats,
            show_modifiers: self.show_modifiers,
            key_label_style: self.key_label_style,
            theme_id: sanitize_theme_id(self.theme_id, DEFAULT_THEME_ID),
            sync_theme_with_system: self.sync_theme_with_system,
            light_theme_id: sanitize_theme_id(self.light_theme_id, DEFAULT_LIGHT_THEME_ID),
            dark_theme_id: sanitize_theme_id(self.dark_theme_id, DEFAULT_DARK_THEME_ID),
        };
        (settings, self.saved_position)
    }
}

struct InnerSettings {
    settings: Settings,
    saved_position: Option<SavedPosition>,
}

pub(crate) struct SettingsState {
    inner: Mutex<InnerSettings>,
    paused: AtomicBool,
    position_save_gen: AtomicU64,
    position_save_scheduled: AtomicBool,
}

impl SettingsState {
    pub(crate) fn load(app: &AppHandle) -> Self {
        let stored = settings_path(app)
            .ok()
            .and_then(|path| read_stored_from_path(&path))
            .unwrap_or_default();
        let (settings, saved_position) = stored.into_sanitized();
        let paused = settings.paused;

        Self {
            inner: Mutex::new(InnerSettings {
                settings,
                saved_position,
            }),
            paused: AtomicBool::new(paused),
            position_save_gen: AtomicU64::new(0),
            position_save_scheduled: AtomicBool::new(false),
        }
    }

    pub(crate) fn get(&self) -> Settings {
        self.lock().settings.clone()
    }

    pub(crate) fn saved_position(&self) -> Option<SavedPosition> {
        self.lock().saved_position
    }

    fn snapshot(&self) -> (Settings, Option<SavedPosition>) {
        let guard = self.lock();
        (guard.settings.clone(), guard.saved_position)
    }

    fn lock(&self) -> MutexGuard<'_, InnerSettings> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Debug, Clone)]
struct PatchOutcome {
    settings: Settings,
    saved_position: Option<SavedPosition>,
    visibility_changed: bool,
    click_through_changed: bool,
    position_preset_changed: bool,
    geometry_changed: bool,
    persisted_changed: bool,
}

fn clamp_opacity(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(MIN_HUD_OPACITY, MAX_HUD_OPACITY)
    } else {
        DEFAULT_HUD_OPACITY
    }
}

fn normalize_auto_hide_ms(ms: u32) -> u32 {
    if ALLOWED_AUTO_HIDE_MS.contains(&ms) {
        return ms;
    }

    ALLOWED_AUTO_HIDE_MS
        .into_iter()
        .min_by_key(|&allowed| allowed.abs_diff(ms))
        .unwrap_or(DEFAULT_AUTO_HIDE_MS)
}

fn sanitize_theme_id(candidate: String, fallback: &str) -> String {
    if themes::is_valid_theme_id(&candidate) {
        candidate
    } else {
        fallback.to_string()
    }
}

fn validate_patch_theme_id(field: &str, id: &str) -> Result<String, String> {
    if themes::is_valid_theme_id(id) {
        Ok(id.to_string())
    } else {
        Err(format!(
            "Invalid theme ID for '{field}': '{id}' must match ^[a-z0-9][a-z0-9-]{{0,47}}$."
        ))
    }
}

fn apply_patch_to_values(
    current: &Settings,
    current_saved_position: Option<SavedPosition>,
    patch: &SettingsPatch,
) -> Result<PatchOutcome, String> {
    let mut next = current.clone();
    let mut next_saved_position = current_saved_position;

    if let Some(visible) = patch.window_visible {
        next.window_visible = visible;
    }
    if let Some(paused) = patch.paused {
        next.paused = paused;
    }
    if let Some(show_on_startup) = patch.show_on_startup {
        next.show_on_startup = show_on_startup;
    }
    if let Some(key_count) = patch.key_count {
        next.key_count = key_count.clamp(MIN_KEY_COUNT, MAX_KEY_COUNT);
    }
    if let Some(hud_size) = patch.hud_size {
        next.hud_size = hud_size;
    }
    if let Some(hud_opacity) = patch.hud_opacity {
        if !hud_opacity.is_finite() {
            return Err("HUD opacity must be a finite number.".to_string());
        }
        next.hud_opacity = hud_opacity.clamp(MIN_HUD_OPACITY, MAX_HUD_OPACITY);
    }
    if let Some(hud_position) = patch.hud_position {
        next.hud_position = hud_position;
        next_saved_position = None;
    }
    if let Some(click_through) = patch.click_through {
        next.click_through = click_through;
    }
    if let Some(auto_hide_ms) = patch.auto_hide_ms {
        if !ALLOWED_AUTO_HIDE_MS.contains(&auto_hide_ms) {
            return Err(format!(
                "Invalid autoHideMs '{auto_hide_ms}'; allowed values are 0, 1500, 3000, 5000, 10000."
            ));
        }
        next.auto_hide_ms = auto_hide_ms;
    }
    if let Some(collapse_repeats) = patch.collapse_repeats {
        next.collapse_repeats = collapse_repeats;
    }
    if let Some(show_modifiers) = patch.show_modifiers {
        next.show_modifiers = show_modifiers;
    }
    if let Some(key_label_style) = patch.key_label_style {
        next.key_label_style = key_label_style;
    }
    if let Some(theme_id) = patch.theme_id.as_deref() {
        next.theme_id = validate_patch_theme_id("themeId", theme_id)?;
    }
    if let Some(sync_theme_with_system) = patch.sync_theme_with_system {
        next.sync_theme_with_system = sync_theme_with_system;
    }
    if let Some(light_theme_id) = patch.light_theme_id.as_deref() {
        next.light_theme_id = validate_patch_theme_id("lightThemeId", light_theme_id)?;
    }
    if let Some(dark_theme_id) = patch.dark_theme_id.as_deref() {
        next.dark_theme_id = validate_patch_theme_id("darkThemeId", dark_theme_id)?;
    }

    let visibility_changed =
        patch.window_visible.is_some() && next.window_visible != current.window_visible;
    let click_through_changed =
        patch.click_through.is_some() && next.click_through != current.click_through;
    let position_preset_changed = patch.hud_position.is_some();
    let geometry_changed = next.key_count != current.key_count || next.hud_size != current.hud_size;

    let persisted_changed = StoredSettings::from_state(&next, next_saved_position)
        != StoredSettings::from_state(current, current_saved_position);

    Ok(PatchOutcome {
        settings: next,
        saved_position: next_saved_position,
        visibility_changed,
        click_through_changed,
        position_preset_changed,
        geometry_changed,
        persisted_changed,
    })
}

fn fallback_deleted_theme_in_settings(settings: &mut Settings, deleted_id: &str) -> bool {
    if themes::is_builtin_theme_id(deleted_id) {
        return false;
    }

    let mut changed = false;
    if settings.theme_id == deleted_id {
        settings.theme_id = DEFAULT_THEME_ID.to_string();
        changed = true;
    }
    if settings.light_theme_id == deleted_id {
        settings.light_theme_id = DEFAULT_LIGHT_THEME_ID.to_string();
        changed = true;
    }
    if settings.dark_theme_id == deleted_id {
        settings.dark_theme_id = DEFAULT_DARK_THEME_ID.to_string();
        changed = true;
    }
    changed
}

fn reset_position_in_values(
    current: &Settings,
    _saved_position: Option<SavedPosition>,
) -> (Settings, Option<SavedPosition>) {
    (current.clone(), None)
}

fn settings_path(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_config_dir()
        .map(|dir| dir.join(FILE_NAME))
        .map_err(|error| format!("Could not resolve settings directory: {error}"))
}

fn read_stored_from_path(path: &Path) -> Option<StoredSettings> {
    let bytes = match fs::read(path) {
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

fn write_stored_atomic(path: &Path, stored: &StoredSettings) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            format!(
                "Could not create settings directory {}: {error}",
                parent.display()
            )
        })?;
    }

    let json = serde_json::to_vec_pretty(stored)
        .map_err(|error| format!("Could not serialize settings: {error}"))?;

    let temp_path = path.with_extension("json.tmp");
    fs::write(&temp_path, json).map_err(|error| {
        format!(
            "Could not write temporary settings file {}: {error}",
            temp_path.display()
        )
    })?;

    if let Err(error) = fs::rename(&temp_path, path) {
        let _ = fs::remove_file(&temp_path);
        return Err(format!(
            "Could not finalize settings file {}: {error}",
            path.display()
        ));
    }

    Ok(())
}

fn save_to_disk(
    app: &AppHandle,
    settings: &Settings,
    saved_position: Option<SavedPosition>,
) -> Result<(), String> {
    let path = settings_path(app)?;
    let stored = StoredSettings::from_state(settings, saved_position);
    write_stored_atomic(&path, &stored)
}

fn commit_and_broadcast(
    app: &AppHandle,
    settings: Settings,
    saved_position: Option<SavedPosition>,
) -> Settings {
    {
        let state = app.state::<SettingsState>();
        let mut inner = state.lock();
        inner.settings = settings.clone();
        inner.saved_position = saved_position;
        state.paused.store(settings.paused, Ordering::Relaxed);
        state.position_save_gen.fetch_add(1, Ordering::AcqRel);
    }

    tray::sync(app, &settings);
    if let Err(error) = app.emit(CHANGED_EVENT, &settings) {
        log(format!("could not broadcast settings: {error}"));
    }

    settings
}

pub(crate) fn current(app: &AppHandle) -> Settings {
    app.state::<SettingsState>().get()
}

/// Lock-free pause check safe to call on the macOS HID event tap thread.
pub(crate) fn is_paused(app: &AppHandle) -> bool {
    app.try_state::<SettingsState>()
        .is_some_and(|state| state.paused.load(Ordering::Relaxed))
}

pub(crate) fn show_window(app: &AppHandle, visible: bool) -> Result<Settings, String> {
    windows::set_hud_visible(app, visible).map_err(|error| error.to_string())?;
    let (mut next, saved_position) = app.state::<SettingsState>().snapshot();
    next.window_visible = visible;
    Ok(commit_and_broadcast(app, next, saved_position))
}

pub(crate) fn pause(app: &AppHandle, paused: bool) -> Settings {
    let (mut next, saved_position) = app.state::<SettingsState>().snapshot();
    next.paused = paused;
    commit_and_broadcast(app, next, saved_position)
}

pub(crate) fn set_click_through(app: &AppHandle, enabled: bool) -> Result<Settings, String> {
    apply_patch(
        app,
        SettingsPatch {
            click_through: Some(enabled),
            ..Default::default()
        },
    )
}

pub(crate) fn reset_hud_position(app: &AppHandle) -> Result<Settings, String> {
    let (current_settings, current_saved_position) = app.state::<SettingsState>().snapshot();
    let (next, next_saved_position) =
        reset_position_in_values(&current_settings, current_saved_position);

    let window = windows::hud(app).map_err(|error| error.to_string())?;
    windows::place_hud(
        &window,
        next.key_count,
        next.hud_size,
        next.hud_position,
        next_saved_position,
    )
    .map_err(|error| error.to_string())?;

    save_to_disk(app, &next, next_saved_position)?;
    Ok(commit_and_broadcast(app, next, next_saved_position))
}

pub(crate) fn saved_hud_position(app: &AppHandle) -> Option<SavedPosition> {
    app.state::<SettingsState>().saved_position()
}

/// Records a user-dragged HUD coordinate and debounces the atomic disk write.
pub(crate) fn save_hud_position(app: &AppHandle, x: i32, y: i32) {
    let state = app.state::<SettingsState>();
    let pos = SavedPosition { x, y };
    {
        let mut inner = state.lock();
        if inner.saved_position == Some(pos) {
            return;
        }
        inner.saved_position = Some(pos);
    }

    state.position_save_gen.fetch_add(1, Ordering::AcqRel);
    if state.position_save_scheduled.swap(true, Ordering::AcqRel) {
        return;
    }

    let app_handle = app.clone();
    let spawn_result = std::thread::Builder::new()
        .name("settings-position-save".into())
        .spawn(move || {
            loop {
                let state = app_handle.state::<SettingsState>();
                let gen_before = state.position_save_gen.load(Ordering::Acquire);
                std::thread::sleep(POSITION_SAVE_DEBOUNCE);
                let gen_after = state.position_save_gen.load(Ordering::Acquire);
                if gen_before != gen_after {
                    continue;
                }

                let (settings, saved_position) = state.snapshot();
                if let Err(error) = save_to_disk(&app_handle, &settings, saved_position) {
                    log(format!("could not persist HUD position: {error}"));
                }

                state
                    .position_save_scheduled
                    .store(false, Ordering::Release);
                if state.position_save_gen.load(Ordering::Acquire) != gen_after
                    && !state.position_save_scheduled.swap(true, Ordering::AcqRel)
                {
                    continue;
                }
                break;
            }
        });

    if let Err(error) = spawn_result {
        state
            .position_save_scheduled
            .store(false, Ordering::Release);
        log(format!("could not schedule HUD position save: {error}"));
    }
}

/// Falls back any active/light/dark theme references pointing to `deleted_id`
/// back to built-in defaults, persisting atomically and broadcasting updates.
pub(crate) fn handle_deleted_theme(
    app: &AppHandle,
    deleted_id: &str,
) -> Result<Option<Settings>, String> {
    let (mut next, saved_position) = app.state::<SettingsState>().snapshot();
    if !fallback_deleted_theme_in_settings(&mut next, deleted_id) {
        return Ok(None);
    }

    save_to_disk(app, &next, saved_position)?;
    Ok(Some(commit_and_broadcast(app, next, saved_position)))
}

fn apply_patch(app: &AppHandle, patch: SettingsPatch) -> Result<Settings, String> {
    let (current_settings, current_saved_position) = app.state::<SettingsState>().snapshot();
    let mut outcome = apply_patch_to_values(&current_settings, current_saved_position, &patch)?;

    if outcome.click_through_changed {
        windows::apply_hud_click_through(app, outcome.settings.click_through)
            .map_err(|error| error.to_string())?;
    }

    if outcome.position_preset_changed {
        let hud = windows::hud(app).map_err(|error| error.to_string())?;
        windows::place_hud(
            &hud,
            outcome.settings.key_count,
            outcome.settings.hud_size,
            outcome.settings.hud_position,
            None,
        )
        .map_err(|error| error.to_string())?;
    } else if outcome.geometry_changed {
        let hud = windows::hud(app).map_err(|error| error.to_string())?;
        outcome.saved_position = windows::resize_hud(
            &hud,
            outcome.settings.key_count,
            outcome.settings.hud_size,
            outcome.settings.hud_position,
            outcome.saved_position,
        )
        .map_err(|error| error.to_string())?;
    }

    if outcome.visibility_changed {
        windows::set_hud_visible(app, outcome.settings.window_visible)
            .map_err(|error| error.to_string())?;
    }

    let persisted_changed =
        outcome.persisted_changed || outcome.saved_position != current_saved_position;
    if persisted_changed {
        save_to_disk(app, &outcome.settings, outcome.saved_position)?;
    }

    Ok(commit_and_broadcast(
        app,
        outcome.settings,
        outcome.saved_position,
    ))
}

#[tauri::command]
pub(crate) fn get_settings(state: State<'_, SettingsState>) -> Settings {
    state.get()
}

#[tauri::command]
pub(crate) fn update_settings(app: AppHandle, patch: SettingsPatch) -> Result<Settings, String> {
    apply_patch(&app, patch)
}

#[tauri::command]
pub(crate) fn reset_window_position(app: AppHandle) -> Result<Settings, String> {
    reset_hud_position(&app)
}

#[tauri::command]
pub(crate) fn reset_settings(app: AppHandle) -> Result<Settings, String> {
    let defaults = Settings::default();

    let hud = windows::hud(&app).map_err(|error| error.to_string())?;
    windows::apply_hud_click_through(&app, defaults.click_through)
        .map_err(|error| error.to_string())?;
    windows::place_hud(
        &hud,
        defaults.key_count,
        defaults.hud_size,
        defaults.hud_position,
        None,
    )
    .map_err(|error| error.to_string())?;
    windows::set_hud_visible(&app, defaults.window_visible).map_err(|error| error.to_string())?;

    save_to_disk(&app, &defaults, None)?;
    Ok(commit_and_broadcast(&app, defaults, None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU64;

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_settings_file() -> PathBuf {
        let n = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir()
            .join(format!(
                "keytastrophe-settings-test-{}-{n}",
                std::process::id()
            ))
            .join(FILE_NAME)
    }

    #[test]
    fn migrates_legacy_snake_and_camel_key_count() {
        let snake: StoredSettings = serde_json::from_str(r#"{"key_count": 8}"#).unwrap();
        let (settings, saved) = snake.into_sanitized();
        assert_eq!(settings.key_count, 8);
        assert_eq!(settings.hud_size, HudSize::Medium);
        assert_eq!(settings.hud_position, HudPositionPreset::BottomCenter);
        assert_eq!(settings.theme_id, DEFAULT_THEME_ID);
        assert_eq!(settings.light_theme_id, DEFAULT_LIGHT_THEME_ID);
        assert_eq!(settings.dark_theme_id, DEFAULT_DARK_THEME_ID);
        assert!(settings.window_visible);
        assert!(!settings.paused);
        assert!(saved.is_none());

        let camel: StoredSettings = serde_json::from_str(r#"{"keyCount": 7}"#).unwrap();
        let (settings, _) = camel.into_sanitized();
        assert_eq!(settings.key_count, 7);
    }

    #[test]
    fn sanitizes_out_of_bounds_stored_values() {
        let stored: StoredSettings = serde_json::from_str(
            r#"{
                "keyCount": 99,
                "hudOpacity": 0.05,
                "autoHideMs": 4200,
                "themeId": "../evil",
                "lightThemeId": "BAD THEME",
                "darkThemeId": "dracula",
                "showOnStartup": false
            }"#,
        )
        .unwrap();

        let (settings, _) = stored.into_sanitized();
        assert_eq!(settings.key_count, MAX_KEY_COUNT);
        assert!((settings.hud_opacity - MIN_HUD_OPACITY).abs() < f64::EPSILON);
        assert_eq!(settings.auto_hide_ms, 5000);
        assert_eq!(settings.theme_id, DEFAULT_THEME_ID);
        assert_eq!(settings.light_theme_id, DEFAULT_LIGHT_THEME_ID);
        assert_eq!(settings.dark_theme_id, "dracula");
        assert!(!settings.show_on_startup);
        assert!(!settings.window_visible);
        assert!(!settings.paused);
    }

    #[test]
    fn patch_clamps_validates_and_clears_saved_position_on_preset_change() {
        let current = Settings::default();
        let saved = Some(SavedPosition { x: 120, y: 240 });

        let outcome = apply_patch_to_values(
            &current,
            saved,
            &SettingsPatch {
                key_count: Some(1),
                hud_opacity: Some(2.0),
                hud_position: Some(HudPositionPreset::TopRight),
                auto_hide_ms: Some(3000),
                theme_id: Some("tokyo-night".to_string()),
                ..Default::default()
            },
        )
        .unwrap();

        assert_eq!(outcome.settings.key_count, MIN_KEY_COUNT);
        assert!((outcome.settings.hud_opacity - MAX_HUD_OPACITY).abs() < f64::EPSILON);
        assert_eq!(outcome.settings.hud_position, HudPositionPreset::TopRight);
        assert_eq!(outcome.settings.auto_hide_ms, 3000);
        assert_eq!(outcome.settings.theme_id, "tokyo-night");
        assert!(outcome.saved_position.is_none());
        assert!(outcome.position_preset_changed);
        assert!(outcome.geometry_changed);
        assert!(outcome.persisted_changed);

        // Reject invalid autoHideMs, NaN opacity, and bad theme IDs.
        assert!(
            apply_patch_to_values(
                &current,
                None,
                &SettingsPatch {
                    auto_hide_ms: Some(2500),
                    ..Default::default()
                }
            )
            .is_err()
        );
        assert!(
            apply_patch_to_values(
                &current,
                None,
                &SettingsPatch {
                    hud_opacity: Some(f64::NAN),
                    ..Default::default()
                }
            )
            .is_err()
        );
        assert!(
            apply_patch_to_values(
                &current,
                None,
                &SettingsPatch {
                    theme_id: Some("../bad".to_string()),
                    ..Default::default()
                }
            )
            .is_err()
        );
    }

    #[test]
    fn atomic_save_and_load_roundtrip() {
        let path = temp_settings_file();
        let settings = Settings {
            key_count: 7,
            hud_size: HudSize::Large,
            hud_opacity: 0.85,
            hud_position: HudPositionPreset::TopLeft,
            click_through: true,
            auto_hide_ms: 5000,
            theme_id: "catppuccin-mocha".to_string(),
            paused: true, // runtime-only: must not persist
            ..Default::default()
        };

        let saved_pos = Some(SavedPosition { x: 400, y: 500 });
        let stored = StoredSettings::from_state(&settings, saved_pos);
        write_stored_atomic(&path, &stored).unwrap();

        assert!(!path.with_extension("json.tmp").exists());
        let loaded = read_stored_from_path(&path).unwrap();
        assert_eq!(loaded.schema_version, CURRENT_SCHEMA_VERSION);
        let (restored, restored_pos) = loaded.into_sanitized();
        assert_eq!(restored.key_count, 7);
        assert_eq!(restored.hud_size, HudSize::Large);
        assert!((restored.hud_opacity - 0.85).abs() < f64::EPSILON);
        assert_eq!(restored.hud_position, HudPositionPreset::TopLeft);
        assert!(restored.click_through);
        assert_eq!(restored.auto_hide_ms, 5000);
        assert_eq!(restored.theme_id, "catppuccin-mocha");
        assert!(!restored.paused);
        assert_eq!(restored_pos, saved_pos);

        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn deleted_theme_falls_back_all_matching_slots() {
        let mut settings = Settings {
            theme_id: "my-custom".to_string(),
            light_theme_id: "my-custom".to_string(),
            dark_theme_id: "dracula".to_string(),
            ..Default::default()
        };

        assert!(fallback_deleted_theme_in_settings(
            &mut settings,
            "my-custom"
        ));
        assert_eq!(settings.theme_id, DEFAULT_THEME_ID);
        assert_eq!(settings.light_theme_id, DEFAULT_LIGHT_THEME_ID);
        assert_eq!(settings.dark_theme_id, "dracula");

        assert!(!fallback_deleted_theme_in_settings(
            &mut settings,
            "non-matching"
        ));

        // Deleting a custom override for a built-in theme ID restores the built-in
        // instead of resetting settings back to Liquid Glass defaults.
        let mut override_settings = Settings {
            theme_id: "dracula".to_string(),
            light_theme_id: "catppuccin-latte".to_string(),
            dark_theme_id: "dracula".to_string(),
            ..Default::default()
        };
        assert!(!fallback_deleted_theme_in_settings(
            &mut override_settings,
            "dracula"
        ));
        assert_eq!(override_settings.theme_id, "dracula");
        assert_eq!(override_settings.light_theme_id, "catppuccin-latte");
        assert_eq!(override_settings.dark_theme_id, "dracula");
    }

    #[test]
    fn reset_window_position_preserves_anchor_preset_and_clears_saved_position() {
        let current = Settings {
            hud_position: HudPositionPreset::TopRight,
            ..Default::default()
        };
        let dragged = Some(SavedPosition { x: 640, y: 220 });

        let (next, next_saved_position) = reset_position_in_values(&current, dragged);
        assert_eq!(next.hud_position, HudPositionPreset::TopRight);
        assert!(next_saved_position.is_none());
    }

    #[test]
    fn settings_serializes_exact_camel_case_contract() {
        let value = serde_json::to_value(Settings::default()).unwrap();
        let obj = value.as_object().unwrap();
        for key in [
            "windowVisible",
            "paused",
            "showOnStartup",
            "keyCount",
            "hudSize",
            "hudOpacity",
            "hudPosition",
            "clickThrough",
            "autoHideMs",
            "collapseRepeats",
            "showModifiers",
            "keyLabelStyle",
            "themeId",
            "syncThemeWithSystem",
            "lightThemeId",
            "darkThemeId",
        ] {
            assert!(obj.contains_key(key), "missing expected key '{key}'");
        }
        assert_eq!(obj.len(), 16);
        assert_eq!(obj["hudSize"], "medium");
        assert_eq!(obj["hudPosition"], "bottom-center");
        assert_eq!(obj["keyLabelStyle"], "auto");
    }
}
