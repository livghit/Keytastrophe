//! Windows and Linux listener backed by `rdev`.
//!
//! `rdev` reports physical keys via `EventType::KeyPress(Key)` and typed text
//! via `event.name`. Modifiers, navigation keys, function keys, and `Ctrl`
//! chords often have `event.name == None` or raw ASCII control characters, so
//! physical `Key` mapping runs first and `event.name` is only used for
//! printable characters.

#[cfg(any(target_os = "windows", target_os = "linux"))]
use std::io;

#[cfg(any(target_os = "windows", target_os = "linux"))]
use rdev::{EventType, Key, listen};
#[cfg(any(target_os = "windows", target_os = "linux"))]
use tauri::AppHandle;

#[cfg(any(target_os = "windows", target_os = "linux"))]
use crate::keystroke::{forward_key, report_error};

/// Platform-independent mirror of `rdev::Key` so key-mapping logic can be
/// compiled and unit-tested on macOS as well as Windows and Linux.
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

#[cfg(any(target_os = "windows", target_os = "linux"))]
pub(crate) fn spawn(app: AppHandle) -> io::Result<()> {
    super::spawn_thread(move || listen_loop(app))
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
fn listen_loop(app: AppHandle) {
    let app_for_events = app.clone();

    let result = listen(move |event| {
        let EventType::KeyPress(key) = event.event_type else {
            return;
        };

        if let Some(label) = map_rdev_event(key, event.name.as_deref()) {
            forward_key(&app_for_events, label);
        }
    });

    if let Err(error) = result {
        report_error(&app, format!("Keystroke listener failed: {error:?}"));
    }
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
fn map_rdev_event(key: Key, name: Option<&str>) -> Option<String> {
    map_physical_event(from_rdev_key(key), name)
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

fn map_physical_event(key: PhysicalKey, name: Option<&str>) -> Option<String> {
    if let Some(special) = special_key_name(key) {
        return Some(special.to_string());
    }

    if let Some(printable) = name.and_then(normalize_printable_name) {
        return Some(printable);
    }

    fallback_key_name(key).map(str::to_string)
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

fn normalize_printable_name(name: &str) -> Option<String> {
    if name.is_empty() || name.chars().any(char::is_control) {
        return None;
    }

    let mut chars = name.chars();
    if let (Some(ch), None) = (chars.next(), chars.next())
        && ch.is_alphabetic()
    {
        return Some(ch.to_uppercase().to_string());
    }

    Some(name.to_string())
}

fn fallback_key_name(key: PhysicalKey) -> Option<&'static str> {
    Some(match key {
        PhysicalKey::KeyA => "A",
        PhysicalKey::KeyB => "B",
        PhysicalKey::KeyC => "C",
        PhysicalKey::KeyD => "D",
        PhysicalKey::KeyE => "E",
        PhysicalKey::KeyF => "F",
        PhysicalKey::KeyG => "G",
        PhysicalKey::KeyH => "H",
        PhysicalKey::KeyI => "I",
        PhysicalKey::KeyJ => "J",
        PhysicalKey::KeyK => "K",
        PhysicalKey::KeyL => "L",
        PhysicalKey::KeyM => "M",
        PhysicalKey::KeyN => "N",
        PhysicalKey::KeyO => "O",
        PhysicalKey::KeyP => "P",
        PhysicalKey::KeyQ => "Q",
        PhysicalKey::KeyR => "R",
        PhysicalKey::KeyS => "S",
        PhysicalKey::KeyT => "T",
        PhysicalKey::KeyU => "U",
        PhysicalKey::KeyV => "V",
        PhysicalKey::KeyW => "W",
        PhysicalKey::KeyX => "X",
        PhysicalKey::KeyY => "Y",
        PhysicalKey::KeyZ => "Z",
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
            assert_eq!(map_physical_event(key, name), Some(expected.to_string()));
        }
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
            assert_eq!(map_physical_event(key, None), Some(expected.to_string()));
        }
    }

    #[test]
    fn uppercases_printable_single_letters_and_preserves_symbols() {
        assert_eq!(
            map_physical_event(PhysicalKey::KeyA, Some("a")),
            Some("A".to_string())
        );
        assert_eq!(
            map_physical_event(PhysicalKey::SemiColon, Some("ö")),
            Some("Ö".to_string())
        );
        assert_eq!(
            map_physical_event(PhysicalKey::Num1, Some("!")),
            Some("!".to_string())
        );
    }

    #[test]
    fn falls_back_to_physical_key_on_control_chars_or_empty_name() {
        // Ctrl+C yields ETX (0x03) on Windows/X11.
        assert_eq!(
            map_physical_event(PhysicalKey::KeyC, Some("\u{0003}")),
            Some("C".to_string())
        );
        assert_eq!(
            map_physical_event(PhysicalKey::KeyR, Some("")),
            Some("R".to_string())
        );

        let fallbacks = [
            (PhysicalKey::KeyA, "A"),
            (PhysicalKey::KeyB, "B"),
            (PhysicalKey::KeyC, "C"),
            (PhysicalKey::KeyD, "D"),
            (PhysicalKey::KeyE, "E"),
            (PhysicalKey::KeyF, "F"),
            (PhysicalKey::KeyG, "G"),
            (PhysicalKey::KeyH, "H"),
            (PhysicalKey::KeyI, "I"),
            (PhysicalKey::KeyJ, "J"),
            (PhysicalKey::KeyK, "K"),
            (PhysicalKey::KeyL, "L"),
            (PhysicalKey::KeyM, "M"),
            (PhysicalKey::KeyN, "N"),
            (PhysicalKey::KeyO, "O"),
            (PhysicalKey::KeyP, "P"),
            (PhysicalKey::KeyQ, "Q"),
            (PhysicalKey::KeyR, "R"),
            (PhysicalKey::KeyS, "S"),
            (PhysicalKey::KeyT, "T"),
            (PhysicalKey::KeyU, "U"),
            (PhysicalKey::KeyV, "V"),
            (PhysicalKey::KeyW, "W"),
            (PhysicalKey::KeyX, "X"),
            (PhysicalKey::KeyY, "Y"),
            (PhysicalKey::KeyZ, "Z"),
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

        for (key, expected) in fallbacks {
            assert_eq!(map_physical_event(key, None), Some(expected.to_string()));
        }

        assert_eq!(map_physical_event(PhysicalKey::Unknown, None), None);
    }
}
