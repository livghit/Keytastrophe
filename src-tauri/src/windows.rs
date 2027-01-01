//! The floating keystroke HUD window and the Settings window.

use std::{
    path::PathBuf,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use serde::Serialize;
#[cfg(not(target_os = "windows"))]
use tauri::LogicalPosition;
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, Monitor, PhysicalPosition, PhysicalSize, Position,
    Theme, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

use crate::{
    keystroke::log,
    settings::{HudPositionPreset, HudSize, SavedPosition},
};

/// Label of the floating window, as declared in `tauri.conf.json`.
pub(crate) const HUD_LABEL: &str = "main";
const SETTINGS_LABEL: &str = "settings";
const SETTINGS_NAVIGATE_EVENT: &str = "settings:navigate";

/// Margins (in logical points) when anchoring the HUD to screen edges.
const BOTTOM_MARGIN: f64 = 96.0;
const TOP_MARGIN: f64 = 32.0;
const SIDE_MARGIN: f64 = 24.0;

const DEFAULT_HUD_RADIUS: f64 = 25.0;

const SETTINGS_WIDTH: f64 = 680.0;
const SETTINGS_HEIGHT: f64 = 620.0;
const SETTINGS_MIN_WIDTH: f64 = 580.0;
const SETTINGS_MIN_HEIGHT: f64 = 480.0;

const PROGRAMMATIC_MOVE_SUPPRESSION: Duration = Duration::from_millis(400);
#[cfg(target_os = "macos")]
const DISPLAY_CHANGE_SUPPRESSION: Duration = Duration::from_millis(900);

#[derive(Debug, Default)]
struct SuppressionWindow {
    until: Option<Instant>,
}

impl SuppressionWindow {
    const fn new() -> Self {
        Self { until: None }
    }

    fn arm(&mut self, now: Instant, duration: Duration) {
        let deadline = now + duration;
        self.until = Some(match self.until {
            Some(existing) if existing > deadline => existing,
            _ => deadline,
        });
    }

    fn is_active(&mut self, now: Instant) -> bool {
        match self.until {
            Some(deadline) if now <= deadline => true,
            Some(_) => {
                self.until = None;
                false
            }
            None => false,
        }
    }
}

#[derive(Debug, Clone, Copy)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
struct LastSurfaceRequest {
    mode: HudSurfaceMode,
    radius: Option<f64>,
    appearance: Option<Theme>,
}

static PROGRAMMATIC_MOVE_WINDOW: Mutex<SuppressionWindow> = Mutex::new(SuppressionWindow::new());
static LAST_SURFACE_REQUEST: Mutex<Option<LastSurfaceRequest>> = Mutex::new(None);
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

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SettingsNavigatePayload<'a> {
    tab: &'a str,
}

struct SettingsCreationGuard;

impl Drop for SettingsCreationGuard {
    fn drop(&mut self) {
        SETTINGS_CREATING.store(false, Ordering::Release);
    }
}

pub(crate) fn normalize_settings_tab(tab: Option<&str>) -> Option<&'static str> {
    match tab.map(str::trim) {
        Some("themes") => Some("themes"),
        Some("hud") => Some("hud"),
        Some("general") => Some("general"),
        Some("about") => Some("about"),
        _ => None,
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

fn effective_scale(scale_factor: f64) -> f64 {
    if scale_factor.is_finite() && scale_factor > 0.0 {
        scale_factor
    } else {
        1.0
    }
}

/// Converts a physical window coordinate emitted by Tauri (`WindowEvent::Moved`,
/// `outer_position`) into persisted screen coordinates:
/// - On macOS & Linux, converts to logical points via `scale_factor`.
/// - On Windows, virtual desktop coordinates are natively physical across
///   mixed-DPI displays, so physical coordinates are preserved directly.
pub(crate) fn event_position_to_saved(
    position: PhysicalPosition<i32>,
    scale_factor: f64,
) -> SavedPosition {
    #[cfg(target_os = "windows")]
    {
        let _ = scale_factor;
        SavedPosition {
            x: position.x,
            y: position.y,
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        physical_to_logical_position(position, scale_factor)
    }
}

/// Converts a physical window coordinate into logical coordinates using `scale_factor`.
#[cfg_attr(target_os = "windows", allow(dead_code))]
pub(crate) fn physical_to_logical_position(
    position: PhysicalPosition<i32>,
    scale_factor: f64,
) -> SavedPosition {
    let scale = effective_scale(scale_factor);
    SavedPosition {
        x: (f64::from(position.x) / scale).round() as i32,
        y: (f64::from(position.y) / scale).round() as i32,
    }
}

#[cfg_attr(target_os = "windows", allow(dead_code))]
fn logical_work_area(
    position: PhysicalPosition<i32>,
    size: PhysicalSize<u32>,
    scale_factor: f64,
) -> WorkArea {
    let scale = effective_scale(scale_factor);
    WorkArea {
        x: (f64::from(position.x) / scale).round() as i32,
        y: (f64::from(position.y) / scale).round() as i32,
        width: (f64::from(size.width) / scale).round() as i32,
        height: (f64::from(size.height) / scale).round() as i32,
    }
}

#[allow(dead_code)]
fn physical_work_area(position: PhysicalPosition<i32>, size: PhysicalSize<u32>) -> WorkArea {
    WorkArea {
        x: position.x,
        y: position.y,
        width: size.width as i32,
        height: size.height as i32,
    }
}

pub(crate) fn find_work_area_for_position(areas: &[WorkArea], pos: SavedPosition) -> Option<usize> {
    areas.iter().position(|area| {
        pos.x >= area.x
            && pos.x < area.x + area.width
            && pos.y >= area.y
            && pos.y < area.y + area.height
    })
}

pub(crate) fn preset_position_scaled(
    preset: HudPositionPreset,
    width: i32,
    height: i32,
    area: WorkArea,
    margin_scale: f64,
) -> (i32, i32) {
    let scale = effective_scale(margin_scale);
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

#[cfg(test)]
pub(crate) fn preset_position(
    preset: HudPositionPreset,
    width: i32,
    height: i32,
    area: WorkArea,
) -> (i32, i32) {
    preset_position_scaled(preset, width, height, area, 1.0)
}

fn work_area_of(monitor: &Monitor) -> WorkArea {
    let area = monitor.work_area();
    #[cfg(target_os = "windows")]
    {
        physical_work_area(area.position, area.size)
    }
    #[cfg(not(target_os = "windows"))]
    {
        logical_work_area(area.position, area.size, monitor.scale_factor())
    }
}

fn full_area_of(monitor: &Monitor) -> WorkArea {
    #[cfg(target_os = "windows")]
    {
        physical_work_area(*monitor.position(), *monitor.size())
    }
    #[cfg(not(target_os = "windows"))]
    {
        logical_work_area(*monitor.position(), *monitor.size(), monitor.scale_factor())
    }
}

fn monitor_for_position(
    window: &WebviewWindow,
    saved_position: Option<SavedPosition>,
) -> tauri::Result<Option<Monitor>> {
    if let Some(pos) = saved_position
        && let Ok(monitors) = window.available_monitors()
    {
        let work_areas: Vec<WorkArea> = monitors.iter().map(work_area_of).collect();
        if let Some(index) = find_work_area_for_position(&work_areas, pos) {
            return Ok(monitors.into_iter().nth(index));
        }

        let full_areas: Vec<WorkArea> = monitors.iter().map(full_area_of).collect();
        if let Some(index) = find_work_area_for_position(&full_areas, pos) {
            return Ok(monitors.into_iter().nth(index));
        }
    }

    match window.current_monitor()? {
        Some(monitor) => Ok(Some(monitor)),
        None => window.primary_monitor(),
    }
}

fn arm_programmatic_move_suppression_for(duration: Duration) {
    let mut window = PROGRAMMATIC_MOVE_WINDOW
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    window.arm(Instant::now(), duration);
}

fn arm_programmatic_move_suppression() {
    arm_programmatic_move_suppression_for(PROGRAMMATIC_MOVE_SUPPRESSION);
}

fn set_position_programmatically(window: &WebviewWindow, x: i32, y: i32) -> tauri::Result<()> {
    arm_programmatic_move_suppression();
    #[cfg(target_os = "windows")]
    {
        window.set_position(Position::Physical(PhysicalPosition::new(x, y)))
    }
    #[cfg(not(target_os = "windows"))]
    {
        window.set_position(Position::Logical(LogicalPosition::new(
            f64::from(x),
            f64::from(y),
        )))
    }
}

/// Returns `true` if a `WindowEvent::Moved` falls within our programmatic
/// resize/reposition/display-reconfiguration suppression window rather than
/// from a user drag.
pub(crate) fn is_programmatic_move() -> bool {
    let mut window = PROGRAMMATIC_MOVE_WINDOW
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    window.is_active(Instant::now())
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

/// Configures the macOS floating HUD `NSWindow` so it:
/// 1. Appears over native macOS fullscreen Spaces (`FullScreenAuxiliary`).
/// 2. Joins all Spaces cleanly (`CanJoinAllSpaces`), stays put in Mission
///    Control (`Stationary`), and stays out of window cycling (`IgnoresCycle`).
/// 3. Sits at `NSStatusWindowLevel` (above fullscreen apps without blocking
///    Spotlight / Notification Center).
/// 4. Does not become key/main window (`set_focusable(false)`) so dragging or
///    clicking Hide/Retry never steals keyboard focus from the presenter's app.
#[cfg(target_os = "macos")]
pub(crate) fn configure_macos_hud_window(window: &WebviewWindow) {
    use objc2_app_kit::{NSStatusWindowLevel, NSWindow, NSWindowCollectionBehavior};

    if let Err(error) = window.set_focusable(false) {
        log(format!("could not make HUD non-focusable: {error}"));
    }

    let handle = window.clone();
    let _ = window.run_on_main_thread(move || {
        let Ok(ns_window_ptr) = handle.ns_window() else {
            return;
        };

        // SAFETY: Runs on the AppKit main thread while `handle` owns the `NSWindow`.
        unsafe {
            let ns_window = &*(ns_window_ptr as *const NSWindow);
            let mut behavior = ns_window.collectionBehavior();
            behavior |= NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle;
            ns_window.setCollectionBehavior(behavior);
            ns_window.setLevel(NSStatusWindowLevel);
        }
    });
}

/// Registers macOS display-reconfiguration and sleep/wake notification
/// observers so OS-driven window moves never overwrite a user's anchor preset,
/// disconnected monitors automatically re-clamp the HUD onto a visible screen,
/// and waking from sleep verifies/recovers the `CGEventTap`.
#[cfg(target_os = "macos")]
pub(crate) fn install_macos_system_observers(app: AppHandle) {
    use std::ptr::NonNull;

    use block2::RcBlock;
    use objc2_app_kit::{
        NSApplicationDidChangeScreenParametersNotification, NSWorkspace,
        NSWorkspaceDidWakeNotification,
    };
    use objc2_foundation::{NSNotification, NSNotificationCenter};

    let app_for_main = app.clone();
    let _ = app.run_on_main_thread(move || {
        let app_for_screen = app_for_main.clone();
        let screen_block = RcBlock::new(move |_notification: NonNull<NSNotification>| {
            arm_programmatic_move_suppression_for(DISPLAY_CHANGE_SUPPRESSION);
            reclamp_hud_to_active_monitors(&app_for_screen);
        });

        let app_for_wake = app_for_main.clone();
        let wake_block = RcBlock::new(move |_notification: NonNull<NSNotification>| {
            arm_programmatic_move_suppression_for(DISPLAY_CHANGE_SUPPRESSION);
            crate::listener::on_system_wake(&app_for_wake);
            reclamp_hud_to_active_monitors(&app_for_wake);
        });

        // SAFETY: Runs on the AppKit main thread. Observers live for the whole
        // application lifetime, so we intentionally leak the returned tokens.
        unsafe {
            let default_center = NSNotificationCenter::defaultCenter();
            let screen_token = default_center.addObserverForName_object_queue_usingBlock(
                Some(NSApplicationDidChangeScreenParametersNotification),
                None,
                None,
                &screen_block,
            );
            std::mem::forget(screen_token);

            let workspace_center = NSWorkspace::sharedWorkspace().notificationCenter();
            let wake_token = workspace_center.addObserverForName_object_queue_usingBlock(
                Some(NSWorkspaceDidWakeNotification),
                None,
                None,
                &wake_block,
            );
            std::mem::forget(wake_token);
        }
    });
}

#[cfg(target_os = "macos")]
fn reclamp_hud_to_active_monitors(app: &AppHandle) {
    let Ok(window) = hud(app) else {
        return;
    };
    let current = crate::settings::current(app);
    let saved = crate::settings::saved_hud_position(app);
    if let Err(error) = place_hud(
        &window,
        current.key_count,
        current.hud_size,
        current.hud_position,
        saved,
    ) {
        log(format!(
            "could not re-clamp HUD after display or wake event: {error}"
        ));
    }
}

fn resized_custom_position(
    current_pos: SavedPosition,
    current_width: i32,
    new_width: i32,
    new_height: i32,
    area: Option<WorkArea>,
) -> SavedPosition {
    let center_x = current_pos.x + current_width / 2;
    let raw_x = center_x - new_width / 2;
    let raw_y = current_pos.y;

    let (x, y) = match area {
        Some(area) => clamp_to_work_area(raw_x, raw_y, new_width, new_height, area),
        None => (raw_x, raw_y),
    };
    SavedPosition { x, y }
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
    arm_programmatic_move_suppression();
    let (logical_width, logical_height) = hud_dimensions(key_count, hud_size);
    window.set_size(LogicalSize::new(logical_width, logical_height))?;

    let Some(monitor) = monitor_for_position(window, saved_position)? else {
        return Ok(());
    };

    let area = work_area_of(&monitor);

    #[cfg(target_os = "windows")]
    let coord_scale = effective_scale(monitor.scale_factor());
    #[cfg(not(target_os = "windows"))]
    let coord_scale = 1.0;

    let width = (logical_width * coord_scale).round() as i32;
    let height = (logical_height * coord_scale).round() as i32;

    let (x, y) = match saved_position {
        Some(pos) => clamp_to_work_area(pos.x, pos.y, width, height, area),
        None => preset_position_scaled(preset, width, height, area, coord_scale),
    };

    set_position_programmatically(window, x, y)?;
    reclamp_native_glass_radius_if_needed(window, (logical_width, logical_height));
    Ok(())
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

    let scale = effective_scale(window.scale_factor()?);
    let current_pos = event_position_to_saved(window.outer_position()?, scale);
    let outer_size = window.outer_size()?;
    let (logical_width, logical_height) = hud_dimensions(key_count, hud_size);

    let monitor = monitor_for_position(window, Some(current_pos))?;
    let area = monitor.as_ref().map(work_area_of);

    #[cfg(target_os = "windows")]
    let (current_width, new_width, new_height) = {
        let target_scale = monitor
            .as_ref()
            .map(|m| effective_scale(m.scale_factor()))
            .unwrap_or(scale);
        (
            outer_size.width as i32,
            (logical_width * target_scale).round() as i32,
            (logical_height * target_scale).round() as i32,
        )
    };
    #[cfg(not(target_os = "windows"))]
    let (current_width, new_width, new_height) = (
        (f64::from(outer_size.width) / scale).round() as i32,
        logical_width.round() as i32,
        logical_height.round() as i32,
    );

    let next_pos = resized_custom_position(current_pos, current_width, new_width, new_height, area);

    arm_programmatic_move_suppression();
    window.set_size(LogicalSize::new(logical_width, logical_height))?;
    set_position_programmatically(window, next_pos.x, next_pos.y)?;
    reclamp_native_glass_radius_if_needed(window, (logical_width, logical_height));
    Ok(Some(next_pos))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct HudWindowSurfaceSpec {
    pub(crate) use_native_effects: bool,
    pub(crate) use_native_shadow: bool,
    pub(crate) clip_content_layer: bool,
    pub(crate) corner_radius: f64,
}

pub(crate) fn sanitize_hud_corner_radius(radius: Option<f64>) -> f64 {
    radius
        .filter(|r| r.is_finite() && *r >= 0.0)
        .unwrap_or(DEFAULT_HUD_RADIUS)
}

pub(crate) fn clamp_corner_radius_to_bounds(radius: f64, width: f64, height: f64) -> f64 {
    let min_dim = width.min(height);
    if min_dim.is_finite() && min_dim > 0.0 {
        radius.min(min_dim / 2.0)
    } else {
        radius
    }
}

pub(crate) fn hud_surface_spec(
    mode: HudSurfaceMode,
    radius: Option<f64>,
    bounds: Option<(f64, f64)>,
) -> HudWindowSurfaceSpec {
    let requested = sanitize_hud_corner_radius(radius);
    match mode {
        HudSurfaceMode::NativeGlass => {
            let effect_radius = match bounds {
                Some((width, height)) => clamp_corner_radius_to_bounds(requested, width, height),
                None => requested,
            };
            HudWindowSurfaceSpec {
                use_native_effects: true,
                use_native_shadow: true,
                clip_content_layer: false,
                corner_radius: effect_radius,
            }
        }
        HudSurfaceMode::Translucent | HudSurfaceMode::Solid => HudWindowSurfaceSpec {
            use_native_effects: false,
            use_native_shadow: false,
            clip_content_layer: true,
            corner_radius: requested,
        },
    }
}

#[cfg(target_os = "macos")]
fn current_logical_hud_size(window: &WebviewWindow) -> Option<(f64, f64)> {
    let size = window.inner_size().ok()?;
    let scale = effective_scale(window.scale_factor().ok()?);
    Some((
        f64::from(size.width) / scale,
        f64::from(size.height) / scale,
    ))
}

#[cfg(target_os = "macos")]
fn reclamp_native_glass_radius_if_needed(window: &WebviewWindow, bounds: (f64, f64)) {
    let last = *LAST_SURFACE_REQUEST
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let Some(req) = last else {
        return;
    };
    if req.mode != HudSurfaceMode::NativeGlass {
        return;
    }

    if let Err(error) = apply_hud_surface_mode_with_bounds(
        window,
        req.mode,
        req.radius,
        req.appearance,
        Some(bounds),
    ) {
        log(format!(
            "could not re-clamp native glass corner radius after HUD resize: {error}"
        ));
    }
}

#[cfg(not(target_os = "macos"))]
fn reclamp_native_glass_radius_if_needed(_window: &WebviewWindow, _bounds: (f64, f64)) {}

/// Synchronizes native macOS `NSWindow` shadow and `contentView` `CALayer`
/// corner clipping on the AppKit main thread after native window effects have
/// been applied or cleared.
#[cfg(target_os = "macos")]
fn sync_macos_hud_window_chrome(
    window: &WebviewWindow,
    spec: HudWindowSurfaceSpec,
) -> tauri::Result<()> {
    use objc2_app_kit::{NSColor, NSView, NSWindow};

    let handle = window.clone();
    window.run_on_main_thread(move || {
        let Ok(ns_window_ptr) = handle.ns_window() else {
            return;
        };

        // SAFETY: Executed on the AppKit main thread via `run_on_main_thread`,
        // and `ns_window_ptr` is the live `NSWindow` owned by `handle`.
        unsafe {
            let ns_window = &*(ns_window_ptr as *const NSWindow);
            ns_window.setOpaque(false);
            ns_window.setBackgroundColor(Some(&NSColor::clearColor()));
            ns_window.setHasShadow(spec.use_native_shadow);

            if let Some(content_view) = ns_window.contentView() {
                let view: &NSView = &content_view;
                view.setWantsLayer(true);
                if let Some(layer) = view.layer() {
                    if spec.clip_content_layer {
                        layer.setCornerRadius(spec.corner_radius);
                        layer.setMasksToBounds(true);
                    } else {
                        layer.setCornerRadius(0.0);
                        layer.setMasksToBounds(false);
                    }
                }
            }

            ns_window.invalidateShadow();
        }
    })
}

fn parse_theme_appearance(appearance: Option<&str>) -> Result<Option<Theme>, String> {
    match appearance {
        None => Ok(None),
        Some("light") => Ok(Some(Theme::Light)),
        Some("dark") => Ok(Some(Theme::Dark)),
        Some(other) => Err(format!(
            "Unsupported theme appearance '{other}'; expected light or dark."
        )),
    }
}

/// Applies or clears native OS glass/vibrancy effects on the HUD window so
/// native glass themes stay crisp while custom translucent/solid themes render
/// without native tint bleed or rectangular window frame artifacts.
pub(crate) fn apply_hud_surface_mode(
    window: &WebviewWindow,
    mode: HudSurfaceMode,
    radius: Option<f64>,
    appearance: Option<Theme>,
) -> tauri::Result<()> {
    apply_hud_surface_mode_with_bounds(window, mode, radius, appearance, None)
}

fn apply_hud_surface_mode_with_bounds(
    window: &WebviewWindow,
    mode: HudSurfaceMode,
    radius: Option<f64>,
    appearance: Option<Theme>,
    explicit_bounds: Option<(f64, f64)>,
) -> tauri::Result<()> {
    {
        let mut last = LAST_SURFACE_REQUEST
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *last = Some(LastSurfaceRequest {
            mode,
            radius,
            appearance,
        });
    }

    if let Some(theme) = appearance {
        window.set_theme(Some(theme))?;
    }

    #[cfg(target_os = "macos")]
    {
        use tauri::window::{Color, Effect, EffectState, EffectsBuilder};

        let _ = window.set_background_color(Some(Color(0, 0, 0, 0)));
        let bounds = explicit_bounds.or_else(|| current_logical_hud_size(window));
        let spec = hud_surface_spec(mode, radius, bounds);

        if spec.use_native_effects {
            let effects = EffectsBuilder::new()
                .effects([Effect::LiquidGlassRegular, Effect::HudWindow])
                .state(EffectState::Active)
                .radius(spec.corner_radius)
                .build();
            window.set_effects(effects)?;
        } else {
            window.set_effects(None)?;
        }

        sync_macos_hud_window_chrome(window, spec)
    }

    #[cfg(target_os = "windows")]
    {
        use tauri::window::{Effect, EffectsBuilder};

        let _ = explicit_bounds;
        let spec = hud_surface_spec(mode, radius, None);
        window.set_shadow(spec.use_native_shadow)?;
        if spec.use_native_effects {
            let effects = EffectsBuilder::new().effect(Effect::Acrylic).build();
            window.set_effects(effects)
        } else {
            window.set_effects(None)
        }
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = explicit_bounds;
        let spec = hud_surface_spec(mode, radius, None);
        if !spec.use_native_effects {
            window.set_effects(None)?;
        }
        Ok(())
    }
}

#[tauri::command]
pub(crate) fn set_hud_surface_mode(
    app: AppHandle,
    surface_mode: String,
    radius: Option<f64>,
    appearance: Option<String>,
) -> Result<(), String> {
    let mode = HudSurfaceMode::parse(&surface_mode)?;
    let theme = parse_theme_appearance(appearance.as_deref())?;
    let window = hud(&app).map_err(|error| error.to_string())?;
    apply_hud_surface_mode(&window, mode, radius, theme).map_err(|error| error.to_string())
}

fn settings_webview_url(tab: Option<&'static str>) -> WebviewUrl {
    match tab {
        Some(tab_name) => WebviewUrl::App(PathBuf::from(format!("index.html?tab={tab_name}"))),
        None => WebviewUrl::default(),
    }
}

fn emit_settings_navigate(app: &AppHandle, tab: Option<&'static str>) {
    if let Some(tab_name) = tab
        && let Err(error) = app.emit_to(
            SETTINGS_LABEL,
            SETTINGS_NAVIGATE_EVENT,
            SettingsNavigatePayload { tab: tab_name },
        )
    {
        log(format!("could not emit settings navigation event: {error}"));
    }
}

/// Focuses the Settings window, creating it on first use without racing on
/// rapid double-clicks. Optionally navigates to a specific tab (`"themes"`,
/// `"hud"`, `"general"`, `"about"`).
pub(crate) fn open_settings(app: &AppHandle, tab: Option<&str>) {
    let normalized_tab = normalize_settings_tab(tab);

    if let Some(window) = app.get_webview_window(SETTINGS_LABEL) {
        let result = window
            .unminimize()
            .and_then(|()| window.show())
            .and_then(|()| window.set_focus());
        if let Err(error) = result {
            log(format!("could not focus the settings window: {error}"));
        }
        emit_settings_navigate(app, normalized_tab);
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
            emit_settings_navigate(&app, normalized_tab);
            return;
        }

        let result =
            WebviewWindowBuilder::new(&app, SETTINGS_LABEL, settings_webview_url(normalized_tab))
                .title("Keytastrophe Settings")
                .inner_size(SETTINGS_WIDTH, SETTINGS_HEIGHT)
                .min_inner_size(SETTINGS_MIN_WIDTH, SETTINGS_MIN_HEIGHT)
                .resizable(true)
                .maximizable(false)
                .center()
                .visible(true)
                .focused(true)
                .disable_drag_drop_handler()
                .enable_clipboard_access()
                .on_download(|_, _| true)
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
pub(crate) fn open_settings_window(app: AppHandle, tab: Option<String>) -> Result<(), String> {
    open_settings(&app, tab.as_deref());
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
    fn all_six_position_presets_anchor_accurately_in_logical_space() {
        let area = WorkArea {
            x: 100,
            y: 25,
            width: 1512,
            height: 957,
        };
        let width = 336;
        let height = 76;

        // Logical margins: side=24, top=32, bottom=96
        assert_eq!(
            preset_position(HudPositionPreset::BottomCenter, width, height, area),
            (100 + (1512 - 336) / 2, 25 + 957 - 76 - 96)
        );
        assert_eq!(
            preset_position(HudPositionPreset::BottomLeft, width, height, area),
            (100 + 24, 25 + 957 - 76 - 96)
        );
        assert_eq!(
            preset_position(HudPositionPreset::BottomRight, width, height, area),
            (100 + 1512 - 336 - 24, 25 + 957 - 76 - 96)
        );
        assert_eq!(
            preset_position(HudPositionPreset::TopCenter, width, height, area),
            (100 + (1512 - 336) / 2, 25 + 32)
        );
        assert_eq!(
            preset_position(HudPositionPreset::TopLeft, width, height, area),
            (100 + 24, 25 + 32)
        );
        assert_eq!(
            preset_position(HudPositionPreset::TopRight, width, height, area),
            (100 + 1512 - 336 - 24, 25 + 32)
        );
    }

    #[test]
    fn windows_mixed_dpi_physical_virtual_desktop_avoids_overlap_and_scales_margins() {
        // Windows mixed-DPI virtual desktop (raw physical pixels):
        // Primary 2x 4K: physical (0, 0, 3840x2080)
        // Secondary 1x 1080p to the right: physical (3840, 0, 1920x1040)
        let primary_2x =
            physical_work_area(PhysicalPosition::new(0, 0), PhysicalSize::new(3840, 2080));
        let secondary_1x = physical_work_area(
            PhysicalPosition::new(3840, 0),
            PhysicalSize::new(1920, 1040),
        );
        let areas = [primary_2x, secondary_1x];

        assert_eq!(
            find_work_area_for_position(&areas, SavedPosition { x: 2000, y: 500 }),
            Some(0)
        );
        assert_eq!(
            find_work_area_for_position(&areas, SavedPosition { x: 4200, y: 500 }),
            Some(1)
        );

        // Bottom-right on 2x primary scales logical HUD size & margins by 2.0.
        assert_eq!(
            preset_position_scaled(HudPositionPreset::BottomRight, 672, 152, primary_2x, 2.0),
            (3840 - 672 - 48, 2080 - 152 - 192)
        );
        // Bottom-left on 1x secondary keeps 1.0 margins anchored at x = 3840.
        assert_eq!(
            preset_position_scaled(HudPositionPreset::BottomLeft, 336, 76, secondary_1x, 1.0),
            (3840 + 24, 1040 - 76 - 96)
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
    fn mixed_dpi_multi_monitor_logical_matching_avoids_physical_overlap() {
        // macOS mixed-DPI layout:
        // Primary 2x Retina: logical (0, 25, 1512x957) -> physical (0, 50, 3024x1914)
        // External 1x right: logical (1512, 0, 1920x1080) -> physical (1512, 0, 1920x1080)
        let retina_primary = logical_work_area(
            PhysicalPosition::new(0, 50),
            PhysicalSize::new(3024, 1914),
            2.0,
        );
        let external_1x = logical_work_area(
            PhysicalPosition::new(1512, 0),
            PhysicalSize::new(1920, 1080),
            1.0,
        );

        let areas = [retina_primary, external_1x];

        let retina_pos = physical_to_logical_position(PhysicalPosition::new(1000, 800), 2.0);
        assert_eq!(retina_pos, SavedPosition { x: 500, y: 400 });
        assert_eq!(find_work_area_for_position(&areas, retina_pos), Some(0));

        let external_pos = physical_to_logical_position(PhysicalPosition::new(2000, 500), 1.0);
        assert_eq!(external_pos, SavedPosition { x: 2000, y: 500 });
        assert_eq!(find_work_area_for_position(&areas, external_pos), Some(1));

        assert_eq!(
            clamp_to_work_area(external_pos.x, external_pos.y, 336, 76, external_1x),
            (2000, 500)
        );
        assert_eq!(
            clamp_to_work_area(3300, 500, 336, 76, external_1x),
            (1512 + 1920 - 336, 500)
        );
    }

    #[test]
    fn resized_custom_position_centers_and_clamps_in_logical_space() {
        let external_1x = WorkArea {
            x: 1512,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let grown = resized_custom_position(
            SavedPosition { x: 2000, y: 500 },
            336,
            448,
            76,
            Some(external_1x),
        );
        assert_eq!(grown, SavedPosition { x: 1944, y: 500 });

        let clamped_left = resized_custom_position(
            SavedPosition { x: 1520, y: 500 },
            336,
            448,
            76,
            Some(external_1x),
        );
        assert_eq!(clamped_left, SavedPosition { x: 1512, y: 500 });
    }

    #[test]
    fn timed_suppression_window_blocks_async_moves_until_expiry() {
        let start = Instant::now();
        let mut suppression = SuppressionWindow::new();

        assert!(!suppression.is_active(start));

        suppression.arm(start, PROGRAMMATIC_MOVE_SUPPRESSION);
        assert!(suppression.is_active(start));
        assert!(suppression.is_active(start + Duration::from_millis(150)));
        assert!(suppression.is_active(start + PROGRAMMATIC_MOVE_SUPPRESSION));

        // Overlapping shorter arm must not shrink an existing later deadline.
        suppression.arm(start, Duration::from_millis(50));
        assert!(suppression.is_active(start + Duration::from_millis(350)));

        // Once the suppression window elapses, user drags are recorded again.
        let after_expiry = start + PROGRAMMATIC_MOVE_SUPPRESSION + Duration::from_millis(1);
        assert!(!suppression.is_active(after_expiry));
        assert!(!suppression.is_active(after_expiry + Duration::from_secs(1)));
    }

    #[test]
    fn normalizes_known_settings_tabs_and_rejects_unknown_values() {
        assert_eq!(normalize_settings_tab(Some("themes")), Some("themes"));
        assert_eq!(normalize_settings_tab(Some("hud")), Some("hud"));
        assert_eq!(normalize_settings_tab(Some(" general ")), Some("general"));
        assert_eq!(normalize_settings_tab(Some("about")), Some("about"));
        assert_eq!(normalize_settings_tab(Some("../evil")), None);
        assert_eq!(normalize_settings_tab(None), None);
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

    #[test]
    fn theme_appearance_parses_light_dark_and_none() {
        assert_eq!(parse_theme_appearance(None).unwrap(), None);
        assert_eq!(
            parse_theme_appearance(Some("light")).unwrap(),
            Some(Theme::Light)
        );
        assert_eq!(
            parse_theme_appearance(Some("dark")).unwrap(),
            Some(Theme::Dark)
        );
        assert!(parse_theme_appearance(Some("sepia")).is_err());
    }

    #[test]
    fn hud_surface_spec_disables_native_shadow_and_clips_layer_for_painted_themes() {
        let glass = hud_surface_spec(HudSurfaceMode::NativeGlass, Some(25.0), Some((336.0, 76.0)));
        assert!(glass.use_native_effects);
        assert!(glass.use_native_shadow);
        assert!(!glass.clip_content_layer);
        assert_eq!(glass.corner_radius, 25.0);

        let pill_glass = hud_surface_spec(
            HudSurfaceMode::NativeGlass,
            Some(999.0),
            Some((280.0, 64.0)),
        );
        assert_eq!(pill_glass.corner_radius, 32.0);

        for mode in [HudSurfaceMode::Translucent, HudSurfaceMode::Solid] {
            let spec = hud_surface_spec(mode, Some(25.0), Some((336.0, 76.0)));
            assert!(!spec.use_native_effects);
            assert!(!spec.use_native_shadow);
            assert!(spec.clip_content_layer);
            assert_eq!(spec.corner_radius, 25.0);

            let sharp = hud_surface_spec(mode, Some(0.0), Some((336.0, 76.0)));
            assert_eq!(sharp.corner_radius, 0.0);

            let invalid = hud_surface_spec(mode, Some(f64::NAN), Some((336.0, 76.0)));
            assert_eq!(invalid.corner_radius, DEFAULT_HUD_RADIUS);

            let negative = hud_surface_spec(mode, Some(-10.0), Some((336.0, 76.0)));
            assert_eq!(negative.corner_radius, DEFAULT_HUD_RADIUS);
        }
    }
}
