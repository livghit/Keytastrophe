//! Windows and Linux listener backed by `rdev`.
//!
//! `rdev` reports physical keys via `EventType::KeyPress(Key)` /
//! `EventType::KeyRelease(Key)` and typed text via `event.name`. Modifiers,
//! navigation keys, function keys, and `Ctrl` chords often have
//! `event.name == None` or raw ASCII control characters, so physical `Key`
//! mapping runs first and `event.name` is only used for printable characters.
//!
//! `RdevModifierTracker` tracks held physical modifier keys to suppress OS
//! auto-repeat floods while a modifier is held down and to populate canonical
//! chord modifiers on non-modifier key presses.

#[cfg(any(target_os = "windows", target_os = "linux"))]
use std::io;

#[cfg(any(target_os = "windows", target_os = "linux"))]
use rdev::{EventType, Key, ListenError, listen};
#[cfg(any(target_os = "windows", target_os = "linux"))]
use tauri::AppHandle;

#[cfg(any(target_os = "windows", target_os = "linux"))]
use crate::keystroke::{forward_key_with_modifiers, mark_listening, report_error};

/// Platform-independent mirror of `rdev::Key` so key-mapping and modifier
/// tracking logic can be compiled and unit-tested on macOS as well.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PhysicalKey {
    Alt,
    AltGr,
    Backspace,
    CapsLock,
    ControlLeft,
    ControlRight,
    Delete,
    DownArrow,
    End,
    Escape,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
    F13,
    F14,
    F15,
    F16,
    F17,
    F18,
    F19,
    F20,
    Home,
    LeftArrow,
    MetaLeft,
    MetaRight,
    PageDown,
    PageUp,
    Return,
    RightArrow,
    ShiftLeft,
    ShiftRight,
    Space,
    Tab,
    UpArrow,
    PrintScreen,
    ScrollLock,
    Pause,
    NumLock,
    BackQuote,
    Num1,
    Num2,
    Num3,
    Num4,
    Num5,
    Num6,
    Num7,
    Num8,
    Num9,
    Num0,
    Minus,
    Equal,
    KeyQ,
    KeyW,
    KeyE,
    KeyR,
    KeyT,
    KeyY,
    KeyU,
    KeyI,
    KeyO,
    KeyP,
    LeftBracket,
    RightBracket,
    KeyA,
    KeyS,
    KeyD,
    KeyF,
    KeyG,
    KeyH,
    KeyJ,
    KeyK,
    KeyL,
    SemiColon,
    Quote,
    BackSlash,
    IntlBackslash,
    KeyZ,
    KeyX,
    KeyC,
    KeyV,
    KeyB,
    KeyN,
    KeyM,
    Comma,
    Dot,
    Slash,
    Insert,
    KpReturn,
    KpMinus,
    KpPlus,
    KpMultiply,
    KpDivide,
    Kp0,
    Kp1,
    Kp2,
    Kp3,
    Kp4,
    Kp5,
    Kp6,
    Kp7,
    Kp8,
    Kp9,
    KpDelete,
    Function,
    Unknown,
}

#[derive(Debug, Default)]
struct RdevModifierTracker {
    pressed_mask: u16,
}

impl RdevModifierTracker {
    const SHIFT_LEFT: u16 = 1 << 0;
    const SHIFT_RIGHT: u16 = 1 << 1;
    const CONTROL_LEFT: u16 = 1 << 2;
    const CONTROL_RIGHT: u16 = 1 << 3;
    const ALT: u16 = 1 << 4;
    const ALT_GR: u16 = 1 << 5;
    const META_LEFT: u16 = 1 << 6;
    const META_RIGHT: u16 = 1 << 7;
    const CAPS_LOCK: u16 = 1 << 8;
    const FUNCTION: u16 = 1 << 9;

    fn key_bit(key: PhysicalKey) -> Option<u16> {
        Some(match key {
            PhysicalKey::ShiftLeft => Self::SHIFT_LEFT,
            PhysicalKey::ShiftRight => Self::SHIFT_RIGHT,
            PhysicalKey::ControlLeft => Self::CONTROL_LEFT,
            PhysicalKey::ControlRight => Self::CONTROL_RIGHT,
            PhysicalKey::Alt => Self::ALT,
            PhysicalKey::AltGr => Self::ALT_GR,
            PhysicalKey::MetaLeft => Self::META_LEFT,
            PhysicalKey::MetaRight => Self::META_RIGHT,
            PhysicalKey::CapsLock => Self::CAPS_LOCK,
            PhysicalKey::Function => Self::FUNCTION,
            _ => return None,
        })
    }

    fn is_shift_held(&self) -> bool {
        (self.pressed_mask & (Self::SHIFT_LEFT | Self::SHIFT_RIGHT)) != 0
    }

    /// Returns canonical held modifier names in cross-platform order
    /// (`Control`, `Alt`, `Shift`, `Super`).
    fn active_chord_modifiers(&self) -> Vec<String> {
        let mut mods = Vec::with_capacity(4);
        if (self.pressed_mask & (Self::CONTROL_LEFT | Self::CONTROL_RIGHT)) != 0 {
            mods.push("Control".to_string());
        }
        if (self.pressed_mask & (Self::ALT | Self::ALT_GR)) != 0 {
            mods.push("Alt".to_string());
        }
        if self.is_shift_held() {
            mods.push("Shift".to_string());
        }
        if (self.pressed_mask & (Self::META_LEFT | Self::META_RIGHT)) != 0 {
            mods.push("Super".to_string());
        }
        mods
    }

    /// Tracks a modifier `KeyPress`, suppressing OS auto-repeat events while
    /// the physical modifier key is already held down.
    ///
    /// Returns `Some(true)` if the key is a modifier and newly pressed,
    /// `Some(false)` if it is a modifier repeat to suppress, or `None` if not a modifier.
    fn on_key_press(&mut self, key: PhysicalKey) -> Option<bool> {
        let bit = Self::key_bit(key)?;
        if (self.pressed_mask & bit) != 0 {
            return Some(false);
        }
        self.pressed_mask |= bit;
        Some(true)
    }

    fn on_key_release(&mut self, key: PhysicalKey) {
        if let Some(bit) = Self::key_bit(key) {
            self.pressed_mask &= !bit;
        }
    }

    fn handle_press(
        &mut self,
        key: PhysicalKey,
        name: Option<&str>,
    ) -> Option<(String, Vec<String>)> {
        if let Some(newly_pressed) = self.on_key_press(key) {
            if !newly_pressed {
                return None;
            }
            return special_key_name(key).map(|label| (label.to_string(), Vec::new()));
        }

        let label = map_physical_event(key, name, self.is_shift_held())?;
        Some((label, self.active_chord_modifiers()))
    }
}

#[allow(dead_code)]
fn human_readable_listen_error(kind: &str, wayland_session: bool) -> String {
    match kind {
        "missing_display" if wayland_session => {
            "Global keystroke capture is unavailable under Wayland. Switch to an X11 session to use Keytastrophe on Linux."
                .to_string()
        }
        "missing_display" => {
            "Could not connect to the X11 display server. Ensure DISPLAY is set and an X11 session is running."
                .to_string()
        }
        "xrecord" => {
            "The X11 RECORD extension is unavailable or could not be enabled. Global keystroke capture requires X11 with XRecord support."
                .to_string()
        }
        "keyboard" => {
            "Could not initialize the system keyboard state for keystroke capture.".to_string()
        }
        "key_hook" => {
            "Could not install the Windows keyboard hook. Try restarting Keytastrophe or checking security software restrictions."
                .to_string()
        }
        "mouse_hook" => {
            "Could not install the Windows input hook required by the capture backend.".to_string()
        }
        _ => "Keystroke capture could not be started on this system.".to_string(),
    }
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
fn format_listen_error(error: ListenError) -> String {
    let wayland = crate::permissions::is_wayland_session();
    let kind = match error {
        ListenError::MissingDisplayError => "missing_display",
        ListenError::XRecordExtensionError
        | ListenError::RecordContextError
        | ListenError::RecordContextEnablingError => "xrecord",
        ListenError::KeyboardError => "keyboard",
        ListenError::KeyHookError(_) => "key_hook",
        ListenError::MouseHookError(_) => "mouse_hook",
        ListenError::EventTapError | ListenError::LoopSourceError => "other",
    };
    human_readable_listen_error(kind, wayland)
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
pub(crate) fn spawn(app: AppHandle) -> io::Result<()> {
    super::spawn_thread(move || listen_loop(app))
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
fn listen_loop(app: AppHandle) {
    if crate::permissions::is_wayland_session() {
        // Still allow attempting XWayland? On pure Wayland rdev fails cleanly
        // or silently misses Wayland apps; mark listening only once events flow.
        crate::keystroke::log(
            "Wayland session detected; rdev X11 capture is limited or unavailable",
        );
    }

    let app_for_events = app.clone();
    let mut tracker = RdevModifierTracker::default();
    mark_listening(&app);

    let result = listen(move |event| match event.event_type {
        EventType::KeyPress(key) => {
            let physical = from_rdev_key(key);
            if let Some((label, modifiers)) = tracker.handle_press(physical, event.name.as_deref())
            {
                forward_key_with_modifiers(&app_for_events, label, modifiers);
            }
        }
        EventType::KeyRelease(key) => {
            tracker.on_key_release(from_rdev_key(key));
        }
        _ => {}
    });

    if let Err(error) = result {
        report_error(&app, format_listen_error(error));
    }
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
fn from_rdev_key(key: Key) -> PhysicalKey {
    match key {
        Key::Alt => PhysicalKey::Alt,
        Key::AltGr => PhysicalKey::AltGr,
        Key::Backspace => PhysicalKey::Backspace,
        Key::CapsLock => PhysicalKey::CapsLock,
        Key::ControlLeft => PhysicalKey::ControlLeft,
        Key::ControlRight => PhysicalKey::ControlRight,
        Key::Delete => PhysicalKey::Delete,
        Key::DownArrow => PhysicalKey::DownArrow,
        Key::End => PhysicalKey::End,
        Key::Escape => PhysicalKey::Escape,
        Key::F1 => PhysicalKey::F1,
        Key::F2 => PhysicalKey::F2,
        Key::F3 => PhysicalKey::F3,
        Key::F4 => PhysicalKey::F4,
        Key::F5 => PhysicalKey::F5,
        Key::F6 => PhysicalKey::F6,
        Key::F7 => PhysicalKey::F7,
        Key::F8 => PhysicalKey::F8,
        Key::F9 => PhysicalKey::F9,
        Key::F10 => PhysicalKey::F10,
        Key::F11 => PhysicalKey::F11,
        Key::F12 => PhysicalKey::F12,
        Key::Home => PhysicalKey::Home,
        Key::LeftArrow => PhysicalKey::LeftArrow,
        Key::MetaLeft => PhysicalKey::MetaLeft,
        Key::MetaRight => PhysicalKey::MetaRight,
        Key::PageDown => PhysicalKey::PageDown,
        Key::PageUp => PhysicalKey::PageUp,
        Key::Return => PhysicalKey::Return,
        Key::RightArrow => PhysicalKey::RightArrow,
        Key::ShiftLeft => PhysicalKey::ShiftLeft,
        Key::ShiftRight => PhysicalKey::ShiftRight,
        Key::Space => PhysicalKey::Space,
        Key::Tab => PhysicalKey::Tab,
        Key::UpArrow => PhysicalKey::UpArrow,
        Key::PrintScreen => PhysicalKey::PrintScreen,
        Key::ScrollLock => PhysicalKey::ScrollLock,
        Key::Pause => PhysicalKey::Pause,
        Key::NumLock => PhysicalKey::NumLock,
        Key::BackQuote => PhysicalKey::BackQuote,
        Key::Num1 => PhysicalKey::Num1,
        Key::Num2 => PhysicalKey::Num2,
        Key::Num3 => PhysicalKey::Num3,
        Key::Num4 => PhysicalKey::Num4,
        Key::Num5 => PhysicalKey::Num5,
        Key::Num6 => PhysicalKey::Num6,
        Key::Num7 => PhysicalKey::Num7,
        Key::Num8 => PhysicalKey::Num8,
        Key::Num9 => PhysicalKey::Num9,
        Key::Num0 => PhysicalKey::Num0,
        Key::Minus => PhysicalKey::Minus,
        Key::Equal => PhysicalKey::Equal,
        Key::KeyQ => PhysicalKey::KeyQ,
        Key::KeyW => PhysicalKey::KeyW,
        Key::KeyE => PhysicalKey::KeyE,
        Key::KeyR => PhysicalKey::KeyR,
        Key::KeyT => PhysicalKey::KeyT,
        Key::KeyY => PhysicalKey::KeyY,
        Key::KeyU => PhysicalKey::KeyU,
        Key::KeyI => PhysicalKey::KeyI,
        Key::KeyO => PhysicalKey::KeyO,
        Key::KeyP => PhysicalKey::KeyP,
        Key::LeftBracket => PhysicalKey::LeftBracket,
        Key::RightBracket => PhysicalKey::RightBracket,
        Key::KeyA => PhysicalKey::KeyA,
        Key::KeyS => PhysicalKey::KeyS,
        Key::KeyD => PhysicalKey::KeyD,
        Key::KeyF => PhysicalKey::KeyF,
        Key::KeyG => PhysicalKey::KeyG,
        Key::KeyH => PhysicalKey::KeyH,
        Key::KeyJ => PhysicalKey::KeyJ,
        Key::KeyK => PhysicalKey::KeyK,
        Key::KeyL => PhysicalKey::KeyL,
        Key::SemiColon => PhysicalKey::SemiColon,
        Key::Quote => PhysicalKey::Quote,
        Key::BackSlash => PhysicalKey::BackSlash,
        Key::IntlBackslash => PhysicalKey::IntlBackslash,
        Key::KeyZ => PhysicalKey::KeyZ,
        Key::KeyX => PhysicalKey::KeyX,
        Key::KeyC => PhysicalKey::KeyC,
        Key::KeyV => PhysicalKey::KeyV,
        Key::KeyB => PhysicalKey::KeyB,
        Key::KeyN => PhysicalKey::KeyN,
        Key::KeyM => PhysicalKey::KeyM,
        Key::Comma => PhysicalKey::Comma,
        Key::Dot => PhysicalKey::Dot,
        Key::Slash => PhysicalKey::Slash,
        Key::Insert => PhysicalKey::Insert,
        Key::KpReturn => PhysicalKey::KpReturn,
        Key::KpMinus => PhysicalKey::KpMinus,
        Key::KpPlus => PhysicalKey::KpPlus,
        Key::KpMultiply => PhysicalKey::KpMultiply,
        Key::KpDivide => PhysicalKey::KpDivide,
        Key::Kp0 => PhysicalKey::Kp0,
        Key::Kp1 => PhysicalKey::Kp1,
        Key::Kp2 => PhysicalKey::Kp2,
        Key::Kp3 => PhysicalKey::Kp3,
        Key::Kp4 => PhysicalKey::Kp4,
        Key::Kp5 => PhysicalKey::Kp5,
        Key::Kp6 => PhysicalKey::Kp6,
        Key::Kp7 => PhysicalKey::Kp7,
        Key::Kp8 => PhysicalKey::Kp8,
        Key::Kp9 => PhysicalKey::Kp9,
        Key::KpDelete => PhysicalKey::KpDelete,
        Key::Function => PhysicalKey::Function,
        Key::Unknown(code) => map_unknown_function_key(code),
    }
}

#[cfg(target_os = "windows")]
fn map_unknown_function_key(code: u32) -> PhysicalKey {
    // Win32 VK_F13 (0x7C) .. VK_F20 (0x83)
    match code {
        0x7C => PhysicalKey::F13,
        0x7D => PhysicalKey::F14,
        0x7E => PhysicalKey::F15,
        0x7F => PhysicalKey::F16,
        0x80 => PhysicalKey::F17,
        0x81 => PhysicalKey::F18,
        0x82 => PhysicalKey::F19,
        0x83 => PhysicalKey::F20,
        _ => PhysicalKey::Unknown,
    }
}

#[cfg(target_os = "linux")]
fn map_unknown_function_key(code: u32) -> PhysicalKey {
    // X11 XK_F13 (0xFFCA) .. XK_F20 (0xFFD1)
    match code {
        0xFFCA => PhysicalKey::F13,
        0xFFCB => PhysicalKey::F14,
        0xFFCC => PhysicalKey::F15,
        0xFFCD => PhysicalKey::F16,
        0xFFCE => PhysicalKey::F17,
        0xFFCF => PhysicalKey::F18,
        0xFFD0 => PhysicalKey::F19,
        0xFFD1 => PhysicalKey::F20,
        _ => PhysicalKey::Unknown,
    }
}

fn map_physical_event(key: PhysicalKey, name: Option<&str>, shifted: bool) -> Option<String> {
    if let Some(special) = special_key_name(key) {
        return Some(special.to_string());
    }

    if let Some(printable) = name.and_then(normalize_printable_name) {
        return Some(printable);
    }

    fallback_key_name(key, shifted).map(str::to_string)
}

fn special_key_name(key: PhysicalKey) -> Option<&'static str> {
    Some(match key {
        PhysicalKey::MetaLeft | PhysicalKey::MetaRight => "Super",
        PhysicalKey::ShiftLeft | PhysicalKey::ShiftRight => "Shift",
        PhysicalKey::ControlLeft | PhysicalKey::ControlRight => "Control",
        PhysicalKey::Alt | PhysicalKey::AltGr => "Alt",
        PhysicalKey::Function => "Fn",
        PhysicalKey::CapsLock => "Caps Lock",
        PhysicalKey::Return | PhysicalKey::KpReturn => "Return",
        PhysicalKey::Backspace => "Delete",
        PhysicalKey::Delete | PhysicalKey::KpDelete => "Forward Delete",
        PhysicalKey::Tab => "Tab",
        PhysicalKey::Escape => "Escape",
        PhysicalKey::Space => "Space",
        PhysicalKey::UpArrow => "Up",
        PhysicalKey::DownArrow => "Down",
        PhysicalKey::LeftArrow => "Left",
        PhysicalKey::RightArrow => "Right",
        PhysicalKey::Home => "Home",
        PhysicalKey::End => "End",
        PhysicalKey::PageUp => "Page Up",
        PhysicalKey::PageDown => "Page Down",
        PhysicalKey::Insert => "Insert",
        PhysicalKey::PrintScreen => "Print Screen",
        PhysicalKey::ScrollLock => "Scroll Lock",
        PhysicalKey::Pause => "Pause",
        PhysicalKey::NumLock => "Num Lock",
        PhysicalKey::F1 => "F1",
        PhysicalKey::F2 => "F2",
        PhysicalKey::F3 => "F3",
        PhysicalKey::F4 => "F4",
        PhysicalKey::F5 => "F5",
        PhysicalKey::F6 => "F6",
        PhysicalKey::F7 => "F7",
        PhysicalKey::F8 => "F8",
        PhysicalKey::F9 => "F9",
        PhysicalKey::F10 => "F10",
        PhysicalKey::F11 => "F11",
        PhysicalKey::F12 => "F12",
        PhysicalKey::F13 => "F13",
        PhysicalKey::F14 => "F14",
        PhysicalKey::F15 => "F15",
        PhysicalKey::F16 => "F16",
        PhysicalKey::F17 => "F17",
        PhysicalKey::F18 => "F18",
        PhysicalKey::F19 => "F19",
        PhysicalKey::F20 => "F20",
        _ => return None,
    })
}

/// Preserves natural printable casing (matching macOS `CGEventKeyboardGetUnicodeString`)
/// so the frontend `uppercaseLetters` setting controls display casing uniformly.
fn normalize_printable_name(name: &str) -> Option<String> {
    if name.is_empty() || name.chars().any(char::is_control) {
        return None;
    }
    Some(name.to_string())
}

fn fallback_key_name(key: PhysicalKey, shifted: bool) -> Option<&'static str> {
    let letter = match key {
        PhysicalKey::KeyA => Some(("a", "A")),
        PhysicalKey::KeyB => Some(("b", "B")),
        PhysicalKey::KeyC => Some(("c", "C")),
        PhysicalKey::KeyD => Some(("d", "D")),
        PhysicalKey::KeyE => Some(("e", "E")),
        PhysicalKey::KeyF => Some(("f", "F")),
        PhysicalKey::KeyG => Some(("g", "G")),
        PhysicalKey::KeyH => Some(("h", "H")),
        PhysicalKey::KeyI => Some(("i", "I")),
        PhysicalKey::KeyJ => Some(("j", "J")),
        PhysicalKey::KeyK => Some(("k", "K")),
        PhysicalKey::KeyL => Some(("l", "L")),
        PhysicalKey::KeyM => Some(("m", "M")),
        PhysicalKey::KeyN => Some(("n", "N")),
        PhysicalKey::KeyO => Some(("o", "O")),
        PhysicalKey::KeyP => Some(("p", "P")),
        PhysicalKey::KeyQ => Some(("q", "Q")),
        PhysicalKey::KeyR => Some(("r", "R")),
        PhysicalKey::KeyS => Some(("s", "S")),
        PhysicalKey::KeyT => Some(("t", "T")),
        PhysicalKey::KeyU => Some(("u", "U")),
        PhysicalKey::KeyV => Some(("v", "V")),
        PhysicalKey::KeyW => Some(("w", "W")),
        PhysicalKey::KeyX => Some(("x", "X")),
        PhysicalKey::KeyY => Some(("y", "Y")),
        PhysicalKey::KeyZ => Some(("z", "Z")),
        _ => None,
    };
    if let Some((lower, upper)) = letter {
        return Some(if shifted { upper } else { lower });
    }

    Some(match key {
        PhysicalKey::Num0 | PhysicalKey::Kp0 => "0",
        PhysicalKey::Num1 | PhysicalKey::Kp1 => "1",
        PhysicalKey::Num2 | PhysicalKey::Kp2 => "2",
        PhysicalKey::Num3 | PhysicalKey::Kp3 => "3",
        PhysicalKey::Num4 | PhysicalKey::Kp4 => "4",
        PhysicalKey::Num5 | PhysicalKey::Kp5 => "5",
        PhysicalKey::Num6 | PhysicalKey::Kp6 => "6",
        PhysicalKey::Num7 | PhysicalKey::Kp7 => "7",
        PhysicalKey::Num8 | PhysicalKey::Kp8 => "8",
        PhysicalKey::Num9 | PhysicalKey::Kp9 => "9",
        PhysicalKey::Minus | PhysicalKey::KpMinus => "-",
        PhysicalKey::Equal => "=",
        PhysicalKey::KpPlus => "+",
        PhysicalKey::KpMultiply => "*",
        PhysicalKey::KpDivide => "/",
        PhysicalKey::LeftBracket => "[",
        PhysicalKey::RightBracket => "]",
        PhysicalKey::SemiColon => ";",
        PhysicalKey::Quote => "'",
        PhysicalKey::BackQuote => "`",
        PhysicalKey::BackSlash | PhysicalKey::IntlBackslash => "\\",
        PhysicalKey::Comma => ",",
        PhysicalKey::Dot => ".",
        PhysicalKey::Slash => "/",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_modifiers_and_action_keys_before_event_name() {
        let cases = [
            (PhysicalKey::MetaLeft, None, "Super"),
            (PhysicalKey::MetaRight, None, "Super"),
            (PhysicalKey::ShiftLeft, None, "Shift"),
            (PhysicalKey::ShiftRight, None, "Shift"),
            (PhysicalKey::ControlLeft, None, "Control"),
            (PhysicalKey::ControlRight, None, "Control"),
            (PhysicalKey::Alt, None, "Alt"),
            (PhysicalKey::AltGr, None, "Alt"),
            (PhysicalKey::Function, None, "Fn"),
            (PhysicalKey::CapsLock, None, "Caps Lock"),
            (PhysicalKey::Return, Some("\r"), "Return"),
            (PhysicalKey::KpReturn, Some("\n"), "Return"),
            (PhysicalKey::Backspace, Some("\u{0008}"), "Delete"),
            (PhysicalKey::Delete, None, "Forward Delete"),
            (PhysicalKey::KpDelete, None, "Forward Delete"),
            (PhysicalKey::Tab, Some("\t"), "Tab"),
            (PhysicalKey::Escape, Some("\u{001b}"), "Escape"),
            (PhysicalKey::Space, Some(" "), "Space"),
            (PhysicalKey::UpArrow, None, "Up"),
            (PhysicalKey::DownArrow, None, "Down"),
            (PhysicalKey::LeftArrow, None, "Left"),
            (PhysicalKey::RightArrow, None, "Right"),
            (PhysicalKey::Home, None, "Home"),
            (PhysicalKey::End, None, "End"),
            (PhysicalKey::PageUp, None, "Page Up"),
            (PhysicalKey::PageDown, None, "Page Down"),
            (PhysicalKey::Insert, None, "Insert"),
            (PhysicalKey::PrintScreen, None, "Print Screen"),
            (PhysicalKey::ScrollLock, None, "Scroll Lock"),
            (PhysicalKey::Pause, None, "Pause"),
            (PhysicalKey::NumLock, None, "Num Lock"),
        ];

        for (key, name, expected) in cases {
            assert_eq!(
                map_physical_event(key, name, false),
                Some(expected.to_string())
            );
        }
    }

    #[test]
    fn suppresses_held_modifier_repeats_and_populates_chord_modifiers() {
        let mut tracker = RdevModifierTracker::default();

        // First press of ControlLeft emits standalone "Control" with no chord modifiers.
        assert_eq!(
            tracker.handle_press(PhysicalKey::ControlLeft, None),
            Some(("Control".to_string(), Vec::new()))
        );
        // OS key-repeat while ControlLeft stays held is suppressed.
        assert_eq!(tracker.handle_press(PhysicalKey::ControlLeft, None), None);
        assert_eq!(tracker.handle_press(PhysicalKey::ControlLeft, None), None);

        // Pressing 'c' while ControlLeft is held emits "c" with ["Control"].
        assert_eq!(
            tracker.handle_press(PhysicalKey::KeyC, Some("\u{0003}")),
            Some(("c".to_string(), vec!["Control".to_string()]))
        );

        // Holding ShiftLeft too yields ["Control", "Shift"] and uppercase fallback "C".
        assert_eq!(
            tracker.handle_press(PhysicalKey::ShiftLeft, None),
            Some(("Shift".to_string(), Vec::new()))
        );
        assert_eq!(tracker.handle_press(PhysicalKey::ShiftLeft, None), None);
        assert_eq!(
            tracker.handle_press(PhysicalKey::KeyC, Some("\u{0003}")),
            Some((
                "C".to_string(),
                vec!["Control".to_string(), "Shift".to_string()]
            ))
        );

        // Releasing ShiftLeft leaves Control active; releasing ControlLeft clears all.
        tracker.on_key_release(PhysicalKey::ShiftLeft);
        assert_eq!(
            tracker.handle_press(PhysicalKey::KeyV, Some("\u{0016}")),
            Some(("v".to_string(), vec!["Control".to_string()]))
        );
        tracker.on_key_release(PhysicalKey::ControlLeft);
        assert_eq!(
            tracker.handle_press(PhysicalKey::KeyV, Some("v")),
            Some(("v".to_string(), Vec::new()))
        );
        // Pressing ControlLeft again after release emits again.
        assert_eq!(
            tracker.handle_press(PhysicalKey::ControlLeft, None),
            Some(("Control".to_string(), Vec::new()))
        );
    }

    #[test]
    fn maps_all_function_keys_f1_through_f20() {
        let keys = [
            (PhysicalKey::F1, "F1"),
            (PhysicalKey::F2, "F2"),
            (PhysicalKey::F3, "F3"),
            (PhysicalKey::F4, "F4"),
            (PhysicalKey::F5, "F5"),
            (PhysicalKey::F6, "F6"),
            (PhysicalKey::F7, "F7"),
            (PhysicalKey::F8, "F8"),
            (PhysicalKey::F9, "F9"),
            (PhysicalKey::F10, "F10"),
            (PhysicalKey::F11, "F11"),
            (PhysicalKey::F12, "F12"),
            (PhysicalKey::F13, "F13"),
            (PhysicalKey::F14, "F14"),
            (PhysicalKey::F15, "F15"),
            (PhysicalKey::F16, "F16"),
            (PhysicalKey::F17, "F17"),
            (PhysicalKey::F18, "F18"),
            (PhysicalKey::F19, "F19"),
            (PhysicalKey::F20, "F20"),
        ];

        for (key, expected) in keys {
            assert_eq!(
                map_physical_event(key, None, false),
                Some(expected.to_string())
            );
        }
    }

    #[test]
    fn preserves_natural_letter_casing_to_match_macos() {
        assert_eq!(
            map_physical_event(PhysicalKey::KeyA, Some("a"), false),
            Some("a".to_string())
        );
        assert_eq!(
            map_physical_event(PhysicalKey::KeyA, Some("A"), true),
            Some("A".to_string())
        );
        assert_eq!(
            map_physical_event(PhysicalKey::SemiColon, Some("ö"), false),
            Some("ö".to_string())
        );
        assert_eq!(
            map_physical_event(PhysicalKey::Num1, Some("!"), true),
            Some("!".to_string())
        );
    }

    #[test]
    fn falls_back_to_physical_key_on_control_chars_or_empty_name() {
        // Ctrl+C yields ETX (0x03) on Windows/X11.
        assert_eq!(
            map_physical_event(PhysicalKey::KeyC, Some("\u{0003}"), false),
            Some("c".to_string())
        );
        assert_eq!(
            map_physical_event(PhysicalKey::KeyC, Some("\u{0003}"), true),
            Some("C".to_string())
        );
        assert_eq!(
            map_physical_event(PhysicalKey::KeyR, Some(""), false),
            Some("r".to_string())
        );

        let fallbacks = [
            (PhysicalKey::KeyA, "a", "A"),
            (PhysicalKey::KeyB, "b", "B"),
            (PhysicalKey::KeyC, "c", "C"),
            (PhysicalKey::KeyD, "d", "D"),
            (PhysicalKey::KeyE, "e", "E"),
            (PhysicalKey::KeyF, "f", "F"),
            (PhysicalKey::KeyG, "g", "G"),
            (PhysicalKey::KeyH, "h", "H"),
            (PhysicalKey::KeyI, "i", "I"),
            (PhysicalKey::KeyJ, "j", "J"),
            (PhysicalKey::KeyK, "k", "K"),
            (PhysicalKey::KeyL, "l", "L"),
            (PhysicalKey::KeyM, "m", "M"),
            (PhysicalKey::KeyN, "n", "N"),
            (PhysicalKey::KeyO, "o", "O"),
            (PhysicalKey::KeyP, "p", "P"),
            (PhysicalKey::KeyQ, "q", "Q"),
            (PhysicalKey::KeyR, "r", "R"),
            (PhysicalKey::KeyS, "s", "S"),
            (PhysicalKey::KeyT, "t", "T"),
            (PhysicalKey::KeyU, "u", "U"),
            (PhysicalKey::KeyV, "v", "V"),
            (PhysicalKey::KeyW, "w", "W"),
            (PhysicalKey::KeyX, "x", "X"),
            (PhysicalKey::KeyY, "y", "Y"),
            (PhysicalKey::KeyZ, "z", "Z"),
        ];
        for (key, lower, upper) in fallbacks {
            assert_eq!(
                map_physical_event(key, None, false),
                Some(lower.to_string())
            );
            assert_eq!(map_physical_event(key, None, true), Some(upper.to_string()));
        }

        let symbols = [
            (PhysicalKey::Num0, "0"),
            (PhysicalKey::Num1, "1"),
            (PhysicalKey::Num2, "2"),
            (PhysicalKey::Num3, "3"),
            (PhysicalKey::Num4, "4"),
            (PhysicalKey::Num5, "5"),
            (PhysicalKey::Num6, "6"),
            (PhysicalKey::Num7, "7"),
            (PhysicalKey::Num8, "8"),
            (PhysicalKey::Num9, "9"),
            (PhysicalKey::Kp0, "0"),
            (PhysicalKey::Kp1, "1"),
            (PhysicalKey::Kp2, "2"),
            (PhysicalKey::Kp3, "3"),
            (PhysicalKey::Kp4, "4"),
            (PhysicalKey::Kp5, "5"),
            (PhysicalKey::Kp6, "6"),
            (PhysicalKey::Kp7, "7"),
            (PhysicalKey::Kp8, "8"),
            (PhysicalKey::Kp9, "9"),
            (PhysicalKey::Minus, "-"),
            (PhysicalKey::KpMinus, "-"),
            (PhysicalKey::Equal, "="),
            (PhysicalKey::KpPlus, "+"),
            (PhysicalKey::KpMultiply, "*"),
            (PhysicalKey::KpDivide, "/"),
            (PhysicalKey::LeftBracket, "["),
            (PhysicalKey::RightBracket, "]"),
            (PhysicalKey::SemiColon, ";"),
            (PhysicalKey::Quote, "'"),
            (PhysicalKey::BackQuote, "`"),
            (PhysicalKey::BackSlash, "\\"),
            (PhysicalKey::IntlBackslash, "\\"),
            (PhysicalKey::Comma, ","),
            (PhysicalKey::Dot, "."),
            (PhysicalKey::Slash, "/"),
        ];

        for (key, expected) in symbols {
            assert_eq!(
                map_physical_event(key, None, false),
                Some(expected.to_string())
            );
        }

        assert_eq!(map_physical_event(PhysicalKey::Unknown, None, false), None);
    }

    #[test]
    fn human_readable_errors_never_leak_debug_names() {
        let wayland_msg = human_readable_listen_error("missing_display", true);
        assert!(wayland_msg.contains("Wayland"));
        assert!(!wayland_msg.contains("MissingDisplayError"));

        let hook_msg = human_readable_listen_error("key_hook", false);
        assert!(hook_msg.contains("Windows keyboard hook"));
    }
}
