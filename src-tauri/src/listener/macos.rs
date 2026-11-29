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

use core_foundation::base::TCFType;
use core_foundation::mach_port::CFMachPort;
use core_foundation::runloop::{CFRunLoop, kCFRunLoopCommonModes};
use core_graphics::event::{
    CGEvent, CGEventFlags, CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement,
    CGEventType, CallbackResult, EventField,
};
use foreign_types::ForeignType;
use tauri::AppHandle;

use crate::keystroke::{forward_key, log, report_error};

const EVENT_TAP_ERROR: &str = concat!(
    "Could not create the keyboard event tap. ",
    "Grant Keytastrophe Accessibility and Input Monitoring permission in ",
    "System Settings → Privacy & Security, then restart the app."
);

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventKeyboardGetUnicodeString(
        event: *mut c_void,
        max_string_length: u64,
        actual_string_length: *mut u64,
        unicode_string: *mut u16,
    );
    fn CGEventTapEnable(tap: *mut c_void, enable: bool);
}

pub(crate) fn spawn(app: AppHandle) -> io::Result<()> {
    super::spawn_thread(move || listen(app))
}

fn listen(app: AppHandle) {
    // Shared so the callback can re-enable the tap after macOS disables it
    // (timeout or secure input). A raw tap cannot reference itself while it is
    // being constructed, so the port is stored after creation.
    let tap_port: Rc<RefCell<Option<CFMachPort>>> = Rc::new(RefCell::new(None));
    let tap_port_for_callback = Rc::clone(&tap_port);
    let app_for_callback = app.clone();

    // SAFETY: the callback owns everything it captures (`'static`), and the
    // tap is dropped before this function returns.
    let tap = unsafe {
        CGEventTap::new_unchecked(
            CGEventTapLocation::HID,
            CGEventTapPlacement::HeadInsertEventTap,
            CGEventTapOptions::ListenOnly,
            vec![CGEventType::KeyDown, CGEventType::FlagsChanged],
            move |_proxy, event_type, event| {
                handle_event(&app_for_callback, &tap_port_for_callback, event_type, event);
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

    *tap_port.borrow_mut() = Some(tap.mach_port().clone());

    let source = match tap.mach_port().create_runloop_source(0) {
        Ok(source) => source,
        Err(()) => {
            report_error(&app, "Could not create the event tap run loop.");
            return;
        }
    };

    CFRunLoop::get_current().add_source(&source, unsafe { kCFRunLoopCommonModes });
    tap.enable();
    log("keystroke listener started");
    CFRunLoop::run_current();
}

fn handle_event(
    app: &AppHandle,
    tap_port: &RefCell<Option<CFMachPort>>,
    event_type: CGEventType,
    event: &CGEvent,
) {
    match event_type {
        CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput => {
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
            if let Some(key) = key_name(event_type, event) {
                forward_key(app, key);
            }
        }
    }
}

fn key_name(event_type: CGEventType, event: &CGEvent) -> Option<String> {
    let code = event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE);

    if matches!(event_type, CGEventType::FlagsChanged) {
        return modifier_name(code, event.get_flags()).map(str::to_string);
    }

    if let Some(name) = special_key_name(code) {
        return Some(name.to_string());
    }

    unicode_text(event).filter(|text| text.chars().any(|c| !c.is_control()))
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

fn modifier_name(code: i64, flags: CGEventFlags) -> Option<&'static str> {
    let (name, flag) = match code {
        56 | 60 => ("Shift", CGEventFlags::CGEventFlagShift),
        59 | 62 => ("Control", CGEventFlags::CGEventFlagControl),
        58 | 61 => ("Option", CGEventFlags::CGEventFlagAlternate),
        55 | 54 => ("Command", CGEventFlags::CGEventFlagCommand),
        57 => ("Caps Lock", CGEventFlags::CGEventFlagAlphaShift),
        63 => ("Fn", CGEventFlags::CGEventFlagSecondaryFn),
        _ => return None,
    };

    flags.contains(flag).then_some(name)
}

fn special_key_name(code: i64) -> Option<&'static str> {
    Some(match code {
        36 | 76 => "Return",
        48 => "Tab",
        49 => "Space",
        51 => "Delete",
        53 => "Esc",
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
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn special_keys_have_readable_names() {
        assert_eq!(special_key_name(49), Some("Space"));
        assert_eq!(special_key_name(36), Some("Return"));
        assert_eq!(special_key_name(123), Some("←"));
        assert_eq!(special_key_name(0), None);
    }

    #[test]
    fn modifier_names_reflect_flag_state() {
        assert_eq!(
            modifier_name(56, CGEventFlags::CGEventFlagShift),
            Some("Shift")
        );
        assert_eq!(modifier_name(56, CGEventFlags::CGEventFlagNull), None);
        assert_eq!(
            modifier_name(55, CGEventFlags::CGEventFlagCommand),
            Some("Command")
        );
    }
}
