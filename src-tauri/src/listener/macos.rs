//! macOS keyboard listener built on a listen-only `CGEventTap`.
//!
//! `rdev` is deliberately not used on macOS: it resolves typed characters
//! through the Carbon TIS APIs from the event-tap thread, and macOS 26+
//! asserts that those APIs run on the main queue. Reading the event's Unicode
//! string with `CGEventKeyboardGetUnicodeString` avoids TIS entirely.

use std::cell::RefCell;
use std::ffi::c_void;
use std::io;
use std::rc::Rc;
use std::sync::{
    Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;

use core_foundation::base::TCFType;
use core_foundation::mach_port::CFMachPort;
use core_foundation::runloop::{CFRunLoop, kCFRunLoopCommonModes};
use core_graphics::event::{
    CGEvent, CGEventFlags, CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement,
    CGEventType, CallbackResult, EventField,
};
use foreign_types::ForeignType;
use tauri::AppHandle;

use crate::keystroke::{
    forward_key_with_modifiers, log, mark_listening, report_error, update_secure_input_state,
};

const EVENT_TAP_ERROR: &str = concat!(
    "Could not start keyboard capture. ",
    "Grant Keytastrophe Input Monitoring permission in ",
    "System Settings → Privacy & Security → Input Monitoring, then relaunch Keytastrophe."
);

const SECURE_INPUT_POLL_INTERVAL: Duration = Duration::from_millis(1200);

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventKeyboardGetUnicodeString(
        event: *mut c_void,
        max_string_length: u64,
        actual_string_length: *mut u64,
        unicode_string: *mut u16,
    );
    fn CGEventTapEnable(tap: *mut c_void, enable: bool);
    fn CGEventTapIsEnabled(tap: *mut c_void) -> bool;
}

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn IsSecureEventInputEnabled() -> u8;
}

/// Thread-safe handle to the active `CFMachPort` and `CFRunLoop` so the
/// macOS wake observer can re-enable or restart a stalled tap after sleep.
struct ActiveTap {
    port: CFMachPort,
    run_loop: CFRunLoop,
}

// SAFETY: `CFMachPort` (`CGEventTapEnable`/`CGEventTapIsEnabled`) and
// `CFRunLoop` (`CFRunLoopStop`) are documented thread-safe CoreFoundation/CG APIs.
unsafe impl Send for ActiveTap {}

static ACTIVE_TAP: Mutex<Option<ActiveTap>> = Mutex::new(None);
static WAKE_RESPAWN_REQUESTED: AtomicBool = AtomicBool::new(false);
static WAKE_RESET_MODIFIERS: AtomicBool = AtomicBool::new(false);
static SECURE_MONITOR_STARTED: AtomicBool = AtomicBool::new(false);

pub(crate) fn is_secure_input_enabled() -> bool {
    // SAFETY: `IsSecureEventInputEnabled` queries the global WindowServer
    // secure input flag and takes no arguments.
    unsafe { IsSecureEventInputEnabled() != 0 }
}

pub(crate) fn start_secure_input_monitor(app: AppHandle) {
    if SECURE_MONITOR_STARTED.swap(true, Ordering::AcqRel) {
        return;
    }

    let spawn_result = std::thread::Builder::new()
        .name("secure-input-monitor".into())
        .spawn(move || {
            loop {
                let active = is_secure_input_enabled();
                update_secure_input_state(&app, active);
                std::thread::sleep(SECURE_INPUT_POLL_INTERVAL);
            }
        });

    if let Err(error) = spawn_result {
        SECURE_MONITOR_STARTED.store(false, Ordering::Release);
        log(format!("could not start secure input monitor: {error}"));
    }
}

/// Called from `NSWorkspaceDidWakeNotification` after macOS wakes from sleep.
/// Re-enables the `CGEventTap`, resets held modifier state, and triggers a clean
/// tap recreation if the mach port was invalidated across sleep.
pub(crate) fn on_system_wake(_app: &AppHandle) {
    WAKE_RESET_MODIFIERS.store(true, Ordering::Release);

    let guard = ACTIVE_TAP
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let Some(active) = guard.as_ref() else {
        return;
    };

    // SAFETY: `active.port` is a retained `CFMachPort` owned by the live tap.
    let enabled = unsafe {
        let port_ptr = active.port.as_concrete_TypeRef() as *mut c_void;
        CGEventTapEnable(port_ptr, true);
        CGEventTapIsEnabled(port_ptr)
    };

    if !enabled {
        log("event tap disabled after wake; recreating tap");
        WAKE_RESPAWN_REQUESTED.store(true, Ordering::Release);
        active.run_loop.stop();
    }
}

pub(crate) fn spawn(app: AppHandle) -> io::Result<()> {
    super::spawn_thread(move || listen(app))
}

fn listen(app: AppHandle) {
    loop {
        WAKE_RESPAWN_REQUESTED.store(false, Ordering::Release);

        // Shared so the callback can re-enable the tap after macOS disables it
        // (timeout or secure input). A raw tap cannot reference itself while it is
        // being constructed, so the port is stored after creation.
        let tap_port: Rc<RefCell<Option<CFMachPort>>> = Rc::new(RefCell::new(None));
        let tap_port_for_callback = Rc::clone(&tap_port);
        let modifiers = RefCell::new(ModifierTracker::default());
        let app_for_callback = app.clone();

        // SAFETY: the callback owns everything it captures (`'static`), and the
        // tap is dropped before this loop iteration ends.
        let tap = unsafe {
            CGEventTap::new_unchecked(
                CGEventTapLocation::HID,
                CGEventTapPlacement::HeadInsertEventTap,
                CGEventTapOptions::ListenOnly,
                vec![CGEventType::KeyDown, CGEventType::FlagsChanged],
                move |_proxy, event_type, event| {
                    handle_event(
                        &app_for_callback,
                        &tap_port_for_callback,
                        &modifiers,
                        event_type,
                        event,
                    );
                    CallbackResult::Keep
                },
            )
        };

        let tap = match tap {
            Ok(tap) => tap,
            Err(()) => {
                report_error(&app, EVENT_TAP_ERROR);
                return;
            }
        };

        let mach_port = tap.mach_port().clone();
        *tap_port.borrow_mut() = Some(mach_port.clone());

        let source = match tap.mach_port().create_runloop_source(0) {
            Ok(source) => source,
            Err(()) => {
                report_error(&app, "Could not create the event tap run loop.");
                return;
            }
        };

        let run_loop = CFRunLoop::get_current();
        run_loop.add_source(&source, unsafe { kCFRunLoopCommonModes });
        tap.enable();

        {
            let mut active = ACTIVE_TAP
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *active = Some(ActiveTap {
                port: mach_port,
                run_loop: run_loop.clone(),
            });
        }

        mark_listening(&app);
        log("keystroke listener started");
        CFRunLoop::run_current();

        {
            let mut active = ACTIVE_TAP
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            *active = None;
        }
        run_loop.remove_source(&source, unsafe { kCFRunLoopCommonModes });

        if !WAKE_RESPAWN_REQUESTED.swap(false, Ordering::AcqRel) {
            return;
        }
    }
}

fn handle_event(
    app: &AppHandle,
    tap_port: &RefCell<Option<CFMachPort>>,
    modifiers: &RefCell<ModifierTracker>,
    event_type: CGEventType,
    event: &CGEvent,
) {
    if WAKE_RESET_MODIFIERS.swap(false, Ordering::AcqRel)
        && let Ok(mut tracker) = modifiers.try_borrow_mut()
    {
        tracker.reset();
    }

    match event_type {
        CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput => {
            if let Ok(mut tracker) = modifiers.try_borrow_mut() {
                tracker.reset();
            }
            if let Ok(port) = tap_port.try_borrow()
                && let Some(port) = port.as_ref()
            {
                // SAFETY: the port belongs to the tap owned by this thread.
                unsafe {
                    CGEventTapEnable(port.as_concrete_TypeRef() as *mut c_void, true);
                }
            }
        }
        _ => {
            if let Some((key, chord_modifiers)) = resolve_event(event_type, event, modifiers) {
                forward_key_with_modifiers(app, key, chord_modifiers);
            }
        }
    }
}

/// Tracks pressed state per physical modifier keycode so releasing one
/// symmetric modifier (e.g. Left Shift while Right Shift stays held) does not
/// emit a false-positive press event.
#[derive(Default)]
struct ModifierTracker {
    pressed_mask: u16,
}

impl ModifierTracker {
    fn reset(&mut self) {
        self.pressed_mask = 0;
    }

    fn key_bit(code: i64) -> Option<u16> {
        Some(match code {
            56 => 1 << 0, // Left Shift
            60 => 1 << 1, // Right Shift
            59 => 1 << 2, // Left Control
            62 => 1 << 3, // Right Control
            58 => 1 << 4, // Left Option
            61 => 1 << 5, // Right Option
            55 => 1 << 6, // Left Command
            54 => 1 << 7, // Right Command
            57 => 1 << 8, // Caps Lock
            63 => 1 << 9, // Fn
            _ => return None,
        })
    }

    fn sync_released_families(&mut self, flags: CGEventFlags) {
        const SHIFT_BITS: u16 = (1 << 0) | (1 << 1);
        const CONTROL_BITS: u16 = (1 << 2) | (1 << 3);
        const OPTION_BITS: u16 = (1 << 4) | (1 << 5);
        const COMMAND_BITS: u16 = (1 << 6) | (1 << 7);
        const CAPS_LOCK_BIT: u16 = 1 << 8;
        const FN_BIT: u16 = 1 << 9;

        if !flags.contains(CGEventFlags::CGEventFlagShift) {
            self.pressed_mask &= !SHIFT_BITS;
        }
        if !flags.contains(CGEventFlags::CGEventFlagControl) {
            self.pressed_mask &= !CONTROL_BITS;
        }
        if !flags.contains(CGEventFlags::CGEventFlagAlternate) {
            self.pressed_mask &= !OPTION_BITS;
        }
        if !flags.contains(CGEventFlags::CGEventFlagCommand) {
            self.pressed_mask &= !COMMAND_BITS;
        }
        if !flags.contains(CGEventFlags::CGEventFlagAlphaShift) {
            self.pressed_mask &= !CAPS_LOCK_BIT;
        }
        if !flags.contains(CGEventFlags::CGEventFlagSecondaryFn) {
            self.pressed_mask &= !FN_BIT;
        }
    }

    fn on_flags_changed(&mut self, code: i64, flags: CGEventFlags) -> Option<&'static str> {
        self.sync_released_families(flags);

        let (name, flag) = modifier_descriptor(code)?;
        let bit = Self::key_bit(code)?;

        if !flags.contains(flag) {
            self.pressed_mask &= !bit;
            return None;
        }

        if (self.pressed_mask & bit) != 0 {
            // This physical key was already tracked as down while the family
            // flag remains active (its sibling key is still held): release.
            self.pressed_mask &= !bit;
            return None;
        }

        self.pressed_mask |= bit;
        Some(name)
    }
}

/// Extracts canonical held modifier names from `CGEventFlags` in macOS
/// conventional order (`Control`, `Option`, `Shift`, `Command`).
fn active_chord_modifiers(flags: CGEventFlags) -> Vec<String> {
    let mut mods = Vec::with_capacity(4);
    if flags.contains(CGEventFlags::CGEventFlagControl) {
        mods.push("Control".to_string());
    }
    if flags.contains(CGEventFlags::CGEventFlagAlternate) {
        mods.push("Option".to_string());
    }
    if flags.contains(CGEventFlags::CGEventFlagShift) {
        mods.push("Shift".to_string());
    }
    if flags.contains(CGEventFlags::CGEventFlagCommand) {
        mods.push("Command".to_string());
    }
    mods
}

fn modifier_descriptor(code: i64) -> Option<(&'static str, CGEventFlags)> {
    Some(match code {
        56 | 60 => ("Shift", CGEventFlags::CGEventFlagShift),
        59 | 62 => ("Control", CGEventFlags::CGEventFlagControl),
        58 | 61 => ("Option", CGEventFlags::CGEventFlagAlternate),
        55 | 54 => ("Command", CGEventFlags::CGEventFlagCommand),
        57 => ("Caps Lock", CGEventFlags::CGEventFlagAlphaShift),
        63 => ("Fn", CGEventFlags::CGEventFlagSecondaryFn),
        _ => return None,
    })
}

fn resolve_event(
    event_type: CGEventType,
    event: &CGEvent,
    modifiers: &RefCell<ModifierTracker>,
) -> Option<(String, Vec<String>)> {
    let code = event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE);
    let flags = event.get_flags();

    if matches!(event_type, CGEventType::FlagsChanged) {
        return modifiers
            .borrow_mut()
            .on_flags_changed(code, flags)
            .map(|name| (name.to_string(), Vec::new()));
    }

    let key = resolve_key_down(code, flags, unicode_text(event))?;
    let chord_modifiers = active_chord_modifiers(flags);
    Some((key, chord_modifiers))
}

fn resolve_key_down(code: i64, flags: CGEventFlags, unicode: Option<String>) -> Option<String> {
    if let Some(name) = special_key_name(code) {
        return Some(name.to_string());
    }

    if let Some(text) =
        unicode.filter(|text| !text.is_empty() && text.chars().any(|c| !c.is_control()))
    {
        return Some(text);
    }

    ansi_keycode_fallback(code, flags).map(str::to_string)
}

fn unicode_text(event: &CGEvent) -> Option<String> {
    let mut buffer = [0u16; 16];
    let mut length: u64 = 0;

    // SAFETY: `event` is valid for the duration of the tap callback and the
    // buffer is properly sized and aligned.
    unsafe {
        CGEventKeyboardGetUnicodeString(
            event.as_ptr() as *mut c_void,
            buffer.len() as u64,
            &mut length,
            buffer.as_mut_ptr(),
        );
    }

    if length == 0 {
        return None;
    }

    let end = (length as usize).min(buffer.len());
    Some(String::from_utf16_lossy(&buffer[..end]))
}

/// Fallback for `KeyDown` events where `CGEventKeyboardGetUnicodeString`
/// returns ASCII control characters (e.g. `Ctrl+C` -> `\x03`) or an empty
/// string (e.g. dead keys).
fn ansi_keycode_fallback(code: i64, flags: CGEventFlags) -> Option<&'static str> {
    let shifted = flags.contains(CGEventFlags::CGEventFlagShift);
    let uppercase_letter = shifted ^ flags.contains(CGEventFlags::CGEventFlagAlphaShift);

    // Letters (Carbon HIToolbox Events.h ANSI virtual keycodes)
    let letter = match code {
        0 => Some(("a", "A")),
        1 => Some(("s", "S")),
        2 => Some(("d", "D")),
        3 => Some(("f", "F")),
        4 => Some(("h", "H")),
        5 => Some(("g", "G")),
        6 => Some(("z", "Z")),
        7 => Some(("x", "X")),
        8 => Some(("c", "C")),
        9 => Some(("v", "V")),
        11 => Some(("b", "B")),
        12 => Some(("q", "Q")),
        13 => Some(("w", "W")),
        14 => Some(("e", "E")),
        15 => Some(("r", "R")),
        16 => Some(("y", "Y")),
        17 => Some(("t", "T")),
        31 => Some(("o", "O")),
        32 => Some(("u", "U")),
        34 => Some(("i", "I")),
        35 => Some(("p", "P")),
        37 => Some(("l", "L")),
        38 => Some(("j", "J")),
        40 => Some(("k", "K")),
        45 => Some(("n", "N")),
        46 => Some(("m", "M")),
        _ => None,
    };
    if let Some((lower, upper)) = letter {
        return Some(if uppercase_letter { upper } else { lower });
    }

    // Digits and punctuation
    let symbol = match code {
        18 => Some(("1", "!")),
        19 => Some(("2", "@")),
        20 => Some(("3", "#")),
        21 => Some(("4", "$")),
        23 => Some(("5", "%")),
        22 => Some(("6", "^")),
        26 => Some(("7", "&")),
        28 => Some(("8", "*")),
        25 => Some(("9", "(")),
        29 => Some(("0", ")")),
        10 => Some(("§", "±")),
        24 => Some(("=", "+")),
        27 => Some(("-", "_")),
        30 => Some(("]", "}")),
        33 => Some(("[", "{")),
        39 => Some(("'", "\"")),
        41 => Some((";", ":")),
        42 => Some(("\\", "|")),
        43 => Some((",", "<")),
        44 => Some(("/", "?")),
        47 => Some((".", ">")),
        50 => Some(("`", "~")),
        _ => None,
    };
    if let Some((normal, alt)) = symbol {
        return Some(if shifted { alt } else { normal });
    }

    // Numeric keypad
    Some(match code {
        65 => ".",
        67 => "*",
        69 => "+",
        75 => "/",
        78 => "-",
        81 => "=",
        82 => "0",
        83 => "1",
        84 => "2",
        85 => "3",
        86 => "4",
        87 => "5",
        88 => "6",
        89 => "7",
        91 => "8",
        92 => "9",
        _ => return None,
    })
}

fn special_key_name(code: i64) -> Option<&'static str> {
    Some(match code {
        36 | 76 => "Return",
        48 => "Tab",
        49 => "Space",
        51 => "Delete",
        53 => "Esc",
        71 => "Clear",
        114 => "Help",
        117 => "Forward Delete",
        115 => "Home",
        119 => "End",
        116 => "Page Up",
        121 => "Page Down",
        123 => "←",
        124 => "→",
        125 => "↓",
        126 => "↑",
        122 => "F1",
        120 => "F2",
        99 => "F3",
        118 => "F4",
        96 => "F5",
        97 => "F6",
        98 => "F7",
        100 => "F8",
        101 => "F9",
        109 => "F10",
        103 => "F11",
        111 => "F12",
        105 => "F13",
        107 => "F14",
        113 => "F15",
        106 => "F16",
        64 => "F17",
        79 => "F18",
        80 => "F19",
        90 => "F20",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_chord_modifiers_extracts_canonical_order() {
        assert!(active_chord_modifiers(CGEventFlags::CGEventFlagNull).is_empty());

        let all = CGEventFlags::CGEventFlagCommand
            | CGEventFlags::CGEventFlagShift
            | CGEventFlags::CGEventFlagAlternate
            | CGEventFlags::CGEventFlagControl;
        assert_eq!(
            active_chord_modifiers(all),
            vec!["Control", "Option", "Shift", "Command"]
        );

        let cmd_shift = CGEventFlags::CGEventFlagCommand | CGEventFlags::CGEventFlagShift;
        assert_eq!(active_chord_modifiers(cmd_shift), vec!["Shift", "Command"]);

        // Caps Lock and Fn alone do not become chord modifiers.
        let non_chord = CGEventFlags::CGEventFlagAlphaShift | CGEventFlags::CGEventFlagSecondaryFn;
        assert!(active_chord_modifiers(non_chord).is_empty());
    }

    #[test]
    fn secure_input_query_is_safe_off_main_thread() {
        // Verify IsSecureEventInputEnabled does not trap on a background thread on macOS 26+.
        let result = std::thread::spawn(is_secure_input_enabled).join();
        assert!(result.is_ok());
    }

    #[test]
    fn special_keys_have_readable_names() {
        assert_eq!(special_key_name(49), Some("Space"));
        assert_eq!(special_key_name(36), Some("Return"));
        assert_eq!(special_key_name(76), Some("Return"));
        assert_eq!(special_key_name(71), Some("Clear"));
        assert_eq!(special_key_name(114), Some("Help"));
        assert_eq!(special_key_name(123), Some("←"));
        assert_eq!(special_key_name(106), Some("F16"));
        assert_eq!(special_key_name(64), Some("F17"));
        assert_eq!(special_key_name(79), Some("F18"));
        assert_eq!(special_key_name(80), Some("F19"));
        assert_eq!(special_key_name(90), Some("F20"));
        assert_eq!(special_key_name(0), None);
    }

    #[test]
    fn modifier_tracker_handles_single_press_and_release() {
        let mut tracker = ModifierTracker::default();

        assert_eq!(
            tracker.on_flags_changed(56, CGEventFlags::CGEventFlagShift),
            Some("Shift")
        );
        assert_eq!(
            tracker.on_flags_changed(56, CGEventFlags::CGEventFlagNull),
            None
        );
        assert_eq!(
            tracker.on_flags_changed(55, CGEventFlags::CGEventFlagCommand),
            Some("Command")
        );
        assert_eq!(
            tracker.on_flags_changed(55, CGEventFlags::CGEventFlagNull),
            None
        );
    }

    #[test]
    fn modifier_tracker_suppresses_dual_symmetric_release_false_positive() {
        let mut tracker = ModifierTracker::default();

        // Press Left Shift, then press Right Shift while Left Shift stays held.
        assert_eq!(
            tracker.on_flags_changed(56, CGEventFlags::CGEventFlagShift),
            Some("Shift")
        );
        assert_eq!(
            tracker.on_flags_changed(60, CGEventFlags::CGEventFlagShift),
            Some("Shift")
        );

        // Release Left Shift while Right Shift stays held: flag is still set,
        // so we must NOT emit a false-positive "Shift" press.
        assert_eq!(
            tracker.on_flags_changed(56, CGEventFlags::CGEventFlagShift),
            None
        );

        // Pressing Left Shift again while Right Shift is held is a real press.
        assert_eq!(
            tracker.on_flags_changed(56, CGEventFlags::CGEventFlagShift),
            Some("Shift")
        );

        // Releasing both keys clears state cleanly.
        assert_eq!(
            tracker.on_flags_changed(60, CGEventFlags::CGEventFlagShift),
            None
        );
        assert_eq!(
            tracker.on_flags_changed(56, CGEventFlags::CGEventFlagNull),
            None
        );
    }

    #[test]
    fn modifier_tracker_handles_dual_command_and_reset() {
        let mut tracker = ModifierTracker::default();

        assert_eq!(
            tracker.on_flags_changed(55, CGEventFlags::CGEventFlagCommand),
            Some("Command")
        );
        assert_eq!(
            tracker.on_flags_changed(54, CGEventFlags::CGEventFlagCommand),
            Some("Command")
        );
        // Release Right Command while Left Command stays held.
        assert_eq!(
            tracker.on_flags_changed(54, CGEventFlags::CGEventFlagCommand),
            None
        );

        // Tap disabled reset clears tracked state so a fresh press emits again.
        tracker.reset();
        assert_eq!(
            tracker.on_flags_changed(55, CGEventFlags::CGEventFlagCommand),
            Some("Command")
        );
    }

    #[test]
    fn modifier_tracker_handles_caps_lock_with_other_modifiers() {
        let mut tracker = ModifierTracker::default();

        assert_eq!(
            tracker.on_flags_changed(57, CGEventFlags::CGEventFlagAlphaShift),
            Some("Caps Lock")
        );
        assert_eq!(
            tracker.on_flags_changed(
                56,
                CGEventFlags::CGEventFlagAlphaShift | CGEventFlags::CGEventFlagShift
            ),
            Some("Shift")
        );
        assert_eq!(
            tracker.on_flags_changed(56, CGEventFlags::CGEventFlagAlphaShift),
            None
        );
        assert_eq!(
            tracker.on_flags_changed(57, CGEventFlags::CGEventFlagNull),
            None
        );
    }

    #[test]
    fn ctrl_chords_fall_back_from_ascii_control_chars_to_ansi_keys() {
        let ctrl = CGEventFlags::CGEventFlagControl;
        let ctrl_shift = CGEventFlags::CGEventFlagControl | CGEventFlags::CGEventFlagShift;

        // Ctrl+C yields ETX (0x03) from CGEventKeyboardGetUnicodeString.
        assert_eq!(
            resolve_key_down(8, ctrl, Some("\u{0003}".to_string())),
            Some("c".to_string())
        );
        // Ctrl+D yields EOT (0x04), Ctrl+R yields DC2 (0x12), Ctrl+A yields SOH (0x01).
        assert_eq!(
            resolve_key_down(2, ctrl, Some("\u{0004}".to_string())),
            Some("d".to_string())
        );
        assert_eq!(
            resolve_key_down(15, ctrl, Some("\u{0012}".to_string())),
            Some("r".to_string())
        );
        assert_eq!(
            resolve_key_down(0, ctrl, Some("\u{0001}".to_string())),
            Some("a".to_string())
        );
        // Ctrl+Shift+C reflects uppercase letter.
        assert_eq!(
            resolve_key_down(8, ctrl_shift, Some("\u{0003}".to_string())),
            Some("C".to_string())
        );
        // Ctrl+[ yields ESC (0x1B) and Ctrl+] yields GS (0x1D).
        assert_eq!(
            resolve_key_down(33, ctrl, Some("\u{001b}".to_string())),
            Some("[".to_string())
        );
        assert_eq!(
            resolve_key_down(30, ctrl, Some("\u{001d}".to_string())),
            Some("]".to_string())
        );
        // Empty unicode string (e.g. dead key or Ctrl+digit) falls back cleanly.
        assert_eq!(resolve_key_down(18, ctrl, None), Some("1".to_string()));
        assert_eq!(
            resolve_key_down(14, CGEventFlags::CGEventFlagAlternate, Some(String::new())),
            Some("e".to_string())
        );
    }

    #[test]
    fn printable_unicode_takes_precedence_over_ansi_fallback() {
        // Non-US keyboard layout produces a localized character for keycode 0.
        assert_eq!(
            resolve_key_down(0, CGEventFlags::CGEventFlagNull, Some("q".to_string())),
            Some("q".to_string())
        );
        assert_eq!(
            resolve_key_down(41, CGEventFlags::CGEventFlagNull, Some("ö".to_string())),
            Some("ö".to_string())
        );
    }

    #[test]
    fn ansi_fallback_covers_all_letters_digits_and_caps_lock() {
        let ctrl = CGEventFlags::CGEventFlagControl;
        let ctrl_caps = ctrl | CGEventFlags::CGEventFlagAlphaShift;
        let ctrl_shift_caps = ctrl_caps | CGEventFlags::CGEventFlagShift;

        let letters = [
            (0, "a", "A"),
            (11, "b", "B"),
            (8, "c", "C"),
            (2, "d", "D"),
            (14, "e", "E"),
            (3, "f", "F"),
            (5, "g", "G"),
            (4, "h", "H"),
            (34, "i", "I"),
            (38, "j", "J"),
            (40, "k", "K"),
            (37, "l", "L"),
            (46, "m", "M"),
            (45, "n", "N"),
            (31, "o", "O"),
            (35, "p", "P"),
            (12, "q", "Q"),
            (15, "r", "R"),
            (1, "s", "S"),
            (17, "t", "T"),
            (32, "u", "U"),
            (9, "v", "V"),
            (13, "w", "W"),
            (7, "x", "X"),
            (16, "y", "Y"),
            (6, "z", "Z"),
        ];
        for (code, lower, upper) in letters {
            assert_eq!(ansi_keycode_fallback(code, ctrl), Some(lower));
            assert_eq!(ansi_keycode_fallback(code, ctrl_caps), Some(upper));
            // Shift + Caps Lock cancels back to lowercase.
            assert_eq!(ansi_keycode_fallback(code, ctrl_shift_caps), Some(lower));
        }

        let digits = [
            (18, "1", "!"),
            (19, "2", "@"),
            (20, "3", "#"),
            (21, "4", "$"),
            (23, "5", "%"),
            (22, "6", "^"),
            (26, "7", "&"),
            (28, "8", "*"),
            (25, "9", "("),
            (29, "0", ")"),
        ];
        let ctrl_shift = ctrl | CGEventFlags::CGEventFlagShift;
        for (code, plain, shifted) in digits {
            assert_eq!(ansi_keycode_fallback(code, ctrl), Some(plain));
            assert_eq!(ansi_keycode_fallback(code, ctrl_shift), Some(shifted));
        }
    }
}
