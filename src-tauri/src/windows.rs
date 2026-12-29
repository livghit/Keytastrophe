//! The floating keystroke HUD window and the Settings window.

use std::{
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use tauri::{
    AppHandle, LogicalSize, Manager, Monitor, PhysicalPosition, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

use crate::{
    keystroke::log,
    settings::{HudPositionPreset, HudSize, SavedPosition},
};

/// Label of the floating window, as declared in `tauri.conf.json`.
pub(crate) const HUD_LABEL: &str = "main";
const SETTINGS_LABEL: &str = "settings";

/// Margins (in logical points) when anchoring the HUD to screen edges.
const BOTTOM_MARGIN: f64 = 96.0;
const TOP_MARGIN: f64 = 32.0;
const SIDE_MARGIN: f64 = 24.0;

const DEFAULT_HUD_RADIUS: f64 = 25.0;

const SETTINGS_WIDTH: f64 = 680.0;
const SETTINGS_HEIGHT: f64 = 620.0;
const SETTINGS_MIN_WIDTH: f64 = 580.0;
const SETTINGS_MIN_HEIGHT: f64 = 480.0;

const PROGRAMMATIC_MOVE_GRACE: Duration = Duration::from_millis(250);

static PROGRAMMATIC_MOVE: AtomicBool = AtomicBool::new(false);
static LAST_PROGRAMMATIC_POS: Mutex<Option<(i32, i32, Instant)>> = Mutex::new(None);
static SETTINGS_CREATING: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WorkArea {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) width: i32,
    pub(crate) height: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HudSurfaceMode {
    NativeGlass,
    Translucent,
    Solid,
}

impl HudSurfaceMode {
    pub(crate) fn parse(value: &str) -> Result<Self, String> {
        match value {
            "native-glass" => Ok(Self::NativeGlass),
            "translucent" => Ok(Self::Translucent),
            "solid" => Ok(Self::Solid),
            other => Err(format!(
                "Unsupported HUD surface mode '{other}'; expected native-glass, translucent, or solid."
            )),
        }
    }
}

struct ProgrammaticMoveGuard;

impl ProgrammaticMoveGuard {
    fn enter() -> Self {
        PROGRAMMATIC_MOVE.store(true, Ordering::Release);
        Self
    }
}

impl Drop for ProgrammaticMoveGuard {
    fn drop(&mut self) {
        PROGRAMMATIC_MOVE.store(false, Ordering::Release);
    }
}

struct SettingsCreationGuard;

impl Drop for SettingsCreationGuard {
    fn drop(&mut self) {
        SETTINGS_CREATING.store(false, Ordering::Release);
    }
}

/// Computes the exact logical `(width, height)` for the HUD window.
/// Mirrors the v1.0 contract metrics shared with `HudWindow.vue`.
pub(crate) fn hud_dimensions(key_count: u8, hud_size: HudSize) -> (f64, f64) {
    let (keycap, gap, pad_x, hide_slot, height) = match hud_size {
        HudSize::Compact => (40.0, 6.0, 12.0, 32.0, 64.0),
        HudSize::Medium => (48.0, 8.0, 14.0, 36.0, 76.0),
        HudSize::Large => (58.0, 10.0, 16.0, 40.0, 92.0),
    };

    let keys = f64::from(key_count.max(1));
    let width = pad_x * 2.0 + keys * keycap + (keys - 1.0) * gap + hide_slot;
    (width, height)
}

pub(crate) fn clamp_to_work_area(
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    area: WorkArea,
) -> (i32, i32) {
    let max_x = (area.x + area.width - width).max(area.x);
    let max_y = (area.y + area.height - height).max(area.y);
    (x.clamp(area.x, max_x), y.clamp(area.y, max_y))
}

pub(crate) fn preset_position(
    preset: HudPositionPreset,
    width: i32,
    height: i32,
    scale: f64,
    area: WorkArea,
) -> (i32, i32) {
    let side_margin = (SIDE_MARGIN * scale).round() as i32;
    let top_margin = (TOP_MARGIN * scale).round() as i32;
    let bottom_margin = (BOTTOM_MARGIN * scale).round() as i32;

    let center_x = area.x + (area.width - width) / 2;
    let left_x = area.x + side_margin;
    let right_x = area.x + area.width - width - side_margin;
    let top_y = area.y + top_margin;
    let bottom_y = area.y + area.height - height - bottom_margin;

    let (raw_x, raw_y) = match preset {
        HudPositionPreset::BottomCenter => (center_x, bottom_y),
        HudPositionPreset::BottomLeft => (left_x, bottom_y),
        HudPositionPreset::BottomRight => (right_x, bottom_y),
        HudPositionPreset::TopCenter => (center_x, top_y),
        HudPositionPreset::TopLeft => (left_x, top_y),
        HudPositionPreset::TopRight => (right_x, top_y),
    };

    clamp_to_work_area(raw_x, raw_y, width, height, area)
}

fn work_area_of(monitor: &Monitor) -> WorkArea {
    let area = monitor.work_area();
    WorkArea {
        x: area.position.x,
        y: area.position.y,
        width: area.size.width as i32,
        height: area.size.height as i32,
    }
}

fn monitor_for_position(
    window: &WebviewWindow,
    saved_position: Option<SavedPosition>,
) -> tauri::Result<Option<Monitor>> {
    if let Some(pos) = saved_position
        && let Ok(monitors) = window.available_monitors()
    {
        for monitor in monitors {
            let area = work_area_of(&monitor);
            if pos.x >= area.x
                && pos.x < area.x + area.width
                && pos.y >= area.y
                && pos.y < area.y + area.height
            {
                return Ok(Some(monitor));
            }
        }
    }

    match window.current_monitor()? {
        Some(monitor) => Ok(Some(monitor)),
        None => window.primary_monitor(),
    }
}

fn set_position_programmatically(window: &WebviewWindow, x: i32, y: i32) -> tauri::Result<()> {
    {
        let mut last = LAST_PROGRAMMATIC_POS
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *last = Some((x, y, Instant::now()));
    }
    window.set_position(PhysicalPosition::new(x, y))
}

/// Returns `true` if a `WindowEvent::Moved` came from our own placement/resize
/// logic rather than the user dragging the HUD.
pub(crate) fn is_programmatic_move(position: PhysicalPosition<i32>) -> bool {
    if PROGRAMMATIC_MOVE.load(Ordering::Acquire) {
        return true;
    }

    let last = LAST_PROGRAMMATIC_POS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some((tx, ty, at)) = *last
        && at.elapsed() <= PROGRAMMATIC_MOVE_GRACE
        && (position.x - tx).abs() <= 2
        && (position.y - ty).abs() <= 2
    {
        return true;
    }

    false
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

pub(crate) fn apply_hud_click_through(app: &AppHandle, enabled: bool) -> tauri::Result<()> {
    let window = hud(app)?;
    window.set_ignore_cursor_events(enabled)
}

/// Sizes and places the HUD at either the saved custom coordinates (clamped to
/// its monitor work area) or one of the 6 screen-edge anchor presets.
pub(crate) fn place_hud(
    window: &WebviewWindow,
    key_count: u8,
    hud_size: HudSize,
    preset: HudPositionPreset,
    saved_position: Option<SavedPosition>,
) -> tauri::Result<()> {
    let _guard = ProgrammaticMoveGuard::enter();
    let (logical_width, logical_height) = hud_dimensions(key_count, hud_size);
    window.set_size(LogicalSize::new(logical_width, logical_height))?;

    let Some(monitor) = monitor_for_position(window, saved_position)? else {
        return Ok(());
    };

    let scale = monitor.scale_factor();
    let phys_width = (logical_width * scale).round() as i32;
    let phys_height = (logical_height * scale).round() as i32;
    let area = work_area_of(&monitor);

    let (x, y) = match saved_position {
        Some(pos) => clamp_to_work_area(pos.x, pos.y, phys_width, phys_height, area),
        None => preset_position(preset, phys_width, phys_height, scale, area),
    };

    set_position_programmatically(window, x, y)
}

/// Resizes the floating HUD for a new key count or HUD size.
///
/// When anchored to a preset (`saved_position == None`), re-anchors cleanly so
/// corner/edge presets stay aligned to their margins. When placed at a custom
/// dragged location, grows/shrinks around its horizontal center and clamps to
/// the current monitor's work area.
pub(crate) fn resize_hud(
    window: &WebviewWindow,
    key_count: u8,
    hud_size: HudSize,
    preset: HudPositionPreset,
    saved_position: Option<SavedPosition>,
) -> tauri::Result<Option<SavedPosition>> {
    if saved_position.is_none() {
        place_hud(window, key_count, hud_size, preset, None)?;
        return Ok(None);
    }

    let _guard = ProgrammaticMoveGuard::enter();
    let position = window.outer_position()?;
    let outer_size = window.outer_size()?;
    let scale = window.scale_factor()?;

    let (logical_width, logical_height) = hud_dimensions(key_count, hud_size);
    let phys_width = (logical_width * scale).round() as i32;
    let phys_height = (logical_height * scale).round() as i32;

    let center_x = position.x + outer_size.width as i32 / 2;
    let raw_x = center_x - phys_width / 2;
    let raw_y = position.y;

    let (x, y) = match monitor_for_position(window, saved_position)? {
        Some(monitor) => clamp_to_work_area(
            raw_x,
            raw_y,
            phys_width,
            phys_height,
            work_area_of(&monitor),
        ),
        None => (raw_x, raw_y),
    };

    window.set_size(LogicalSize::new(logical_width, logical_height))?;
    set_position_programmatically(window, x, y)?;
    Ok(Some(SavedPosition { x, y }))
}

/// Applies or clears native OS glass/vibrancy effects on the HUD window so
/// native glass themes stay crisp while custom translucent/solid themes render
/// without native tint bleed.
pub(crate) fn apply_hud_surface_mode(
    window: &WebviewWindow,
    mode: HudSurfaceMode,
    radius: Option<f64>,
) -> tauri::Result<()> {
    match mode {
        HudSurfaceMode::NativeGlass => {
            #[cfg(target_os = "macos")]
            {
                use tauri::window::{Effect, EffectState, EffectsBuilder};

                let corner_radius = radius
                    .filter(|r| r.is_finite() && *r >= 0.0)
                    .unwrap_or(DEFAULT_HUD_RADIUS);
                let effects = EffectsBuilder::new()
                    .effects([Effect::LiquidGlassRegular, Effect::HudWindow])
                    .state(EffectState::Active)
                    .radius(corner_radius)
                    .build();
                window.set_effects(effects)
            }
            #[cfg(target_os = "windows")]
            {
                use tauri::window::{Effect, EffectsBuilder};

                let _ = radius;
                let effects = EffectsBuilder::new().effect(Effect::Acrylic).build();
                window.set_effects(effects)
            }
            #[cfg(not(any(target_os = "macos", target_os = "windows")))]
            {
                let _ = (window, radius);
                Ok(())
            }
        }
        HudSurfaceMode::Translucent | HudSurfaceMode::Solid => {
            let _ = radius;
            window.set_effects(None)
        }
    }
}

#[tauri::command]
pub(crate) fn set_hud_surface_mode(
    app: AppHandle,
    surface_mode: String,
    radius: Option<f64>,
) -> Result<(), String> {
    let mode = HudSurfaceMode::parse(&surface_mode)?;
    let window = hud(&app).map_err(|error| error.to_string())?;
    apply_hud_surface_mode(&window, mode, radius).map_err(|error| error.to_string())
}

/// Focuses the Settings window, creating it on first use without racing on
/// rapid double-clicks.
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

    if SETTINGS_CREATING.swap(true, Ordering::AcqRel) {
        return;
    }

    let app = app.clone();
    // Building a window from a menu handler deadlocks on Windows, so build it
    // off the main thread.
    tauri::async_runtime::spawn(async move {
        let _guard = SettingsCreationGuard;

        if let Some(window) = app.get_webview_window(SETTINGS_LABEL) {
            let _ = window
                .unminimize()
                .and_then(|()| window.show())
                .and_then(|()| window.set_focus());
            return;
        }

        let result = WebviewWindowBuilder::new(&app, SETTINGS_LABEL, WebviewUrl::default())
            .title("Keytastrophe Settings")
            .inner_size(SETTINGS_WIDTH, SETTINGS_HEIGHT)
            .min_inner_size(SETTINGS_MIN_WIDTH, SETTINGS_MIN_HEIGHT)
            .resizable(true)
            .maximizable(false)
            .center()
            .visible(true)
            .focused(true)
            .build();

        match result {
            Ok(window) => {
                if let Err(error) = window.set_focus() {
                    log(format!("could not focus the settings window: {error}"));
                }
            }
            Err(error) => {
                log(format!("could not open the settings window: {error}"));
            }
        }
    });
}

#[tauri::command]
pub(crate) fn open_settings_window(app: AppHandle) -> Result<(), String> {
    open_settings(&app);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hud_dimensions_match_v1_contract() {
        assert_eq!(hud_dimensions(5, HudSize::Compact), (280.0, 64.0));
        assert_eq!(hud_dimensions(5, HudSize::Medium), (336.0, 76.0));
        assert_eq!(hud_dimensions(5, HudSize::Large), (402.0, 92.0));

        assert_eq!(hud_dimensions(3, HudSize::Compact), (188.0, 64.0));
        assert_eq!(hud_dimensions(10, HudSize::Medium), (616.0, 76.0));
        assert_eq!(hud_dimensions(10, HudSize::Large), (742.0, 92.0));
    }

    #[test]
    fn all_six_position_presets_anchor_accurately() {
        let area = WorkArea {
            x: 100,
            y: 50,
            width: 1920,
            height: 1030,
        };
        let scale = 2.0;
        let width = 672;
        let height = 152;

        // Margins at 2x: side=48, top=64, bottom=192
        assert_eq!(
            preset_position(HudPositionPreset::BottomCenter, width, height, scale, area),
            (100 + (1920 - 672) / 2, 50 + 1030 - 152 - 192)
        );
        assert_eq!(
            preset_position(HudPositionPreset::BottomLeft, width, height, scale, area),
            (100 + 48, 50 + 1030 - 152 - 192)
        );
        assert_eq!(
            preset_position(HudPositionPreset::BottomRight, width, height, scale, area),
            (100 + 1920 - 672 - 48, 50 + 1030 - 152 - 192)
        );
        assert_eq!(
            preset_position(HudPositionPreset::TopCenter, width, height, scale, area),
            (100 + (1920 - 672) / 2, 50 + 64)
        );
        assert_eq!(
            preset_position(HudPositionPreset::TopLeft, width, height, scale, area),
            (100 + 48, 50 + 64)
        );
        assert_eq!(
            preset_position(HudPositionPreset::TopRight, width, height, scale, area),
            (100 + 1920 - 672 - 48, 50 + 64)
        );
    }

    #[test]
    fn clamp_to_work_area_prevents_offscreen_overflow() {
        let area = WorkArea {
            x: 0,
            y: 25,
            width: 1440,
            height: 875,
        };

        // Left/top overflow
        assert_eq!(clamp_to_work_area(-50, 0, 336, 76, area), (0, 25));
        // Right/bottom overflow
        assert_eq!(
            clamp_to_work_area(1300, 900, 336, 76, area),
            (1440 - 336, 25 + 875 - 76)
        );
        // Interior position unchanged
        assert_eq!(clamp_to_work_area(500, 400, 336, 76, area), (500, 400));
        // Window larger than tiny monitor does not panic
        let tiny = WorkArea {
            x: 10,
            y: 20,
            width: 200,
            height: 50,
        };
        assert_eq!(clamp_to_work_area(-100, 500, 336, 76, tiny), (10, 20));
    }

    #[test]
    fn surface_mode_parses_contract_values() {
        assert_eq!(
            HudSurfaceMode::parse("native-glass").unwrap(),
            HudSurfaceMode::NativeGlass
        );
        assert_eq!(
            HudSurfaceMode::parse("translucent").unwrap(),
            HudSurfaceMode::Translucent
        );
        assert_eq!(
            HudSurfaceMode::parse("solid").unwrap(),
            HudSurfaceMode::Solid
        );
        assert!(HudSurfaceMode::parse("acrylic").is_err());
    }
}
