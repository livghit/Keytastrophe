//! Cross-platform OS permission checks, prompts, System Settings links, and
//! strictly validated external URL launching.

use std::process::Command;

use serde::Serialize;

const MACOS_INPUT_MONITORING_URL: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent";
const MACOS_ACCESSIBILITY_URL: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility";
const MAX_EXTERNAL_URL_LEN: usize = 2048;

#[cfg(target_os = "macos")]
#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    static kAXTrustedCheckOptionPrompt: core_foundation::string::CFStringRef;
    fn AXIsProcessTrusted() -> u8;
    fn AXIsProcessTrustedWithOptions(options: core_foundation::dictionary::CFDictionaryRef) -> u8;
}

#[cfg(target_os = "macos")]
#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGPreflightListenEventAccess() -> bool;
    fn CGRequestListenEventAccess() -> bool;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PermissionStatus {
    pub(crate) input_monitoring: bool,
    pub(crate) accessibility: bool,
    pub(crate) platform: &'static str,
    pub(crate) supported: bool,
    pub(crate) wayland_session: bool,
    pub(crate) accessibility_required: bool,
}

const fn current_platform() -> &'static str {
    #[cfg(target_os = "macos")]
    {
        "macos"
    }
    #[cfg(target_os = "windows")]
    {
        "windows"
    }
    #[cfg(target_os = "linux")]
    {
        "linux"
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    {
        "unknown"
    }
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn is_wayland_env(session_type: Option<&str>, wayland_display: Option<&str>) -> bool {
    let session_is_wayland = session_type
        .map(str::trim)
        .is_some_and(|value| value.eq_ignore_ascii_case("wayland"));
    let display_is_wayland = wayland_display
        .map(str::trim)
        .is_some_and(|value| !value.is_empty());
    session_is_wayland || display_is_wayland
}

#[cfg(target_os = "linux")]
pub(crate) fn is_wayland_session() -> bool {
    let session_type = std::env::var("XDG_SESSION_TYPE").ok();
    let wayland_display = std::env::var("WAYLAND_DISPLAY").ok();
    is_wayland_env(session_type.as_deref(), wayland_display.as_deref())
}

#[cfg(not(target_os = "linux"))]
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(crate) fn is_wayland_session() -> bool {
    false
}

#[cfg(target_os = "macos")]
fn prompt_accessibility_permission() -> bool {
    use core_foundation::{
        base::{CFType, TCFType},
        boolean::CFBoolean,
        dictionary::CFDictionary,
        string::CFString,
    };

    // SAFETY: `kAXTrustedCheckOptionPrompt` is a valid global CFStringRef from
    // ApplicationServices, and `options` stays alive across the C call.
    unsafe {
        let key = CFString::wrap_under_get_rule(kAXTrustedCheckOptionPrompt);
        let value: CFType = CFBoolean::true_value().as_CFType();
        let options = CFDictionary::from_CFType_pairs(&[(key.as_CFType(), value)]);
        AXIsProcessTrustedWithOptions(options.as_concrete_TypeRef()) != 0
    }
}

fn resolve_permission_settings_url(target: &str) -> Result<&'static str, String> {
    match target {
        "input-monitoring" => Ok(MACOS_INPUT_MONITORING_URL),
        "accessibility" => Ok(MACOS_ACCESSIBILITY_URL),
        _ => Err(format!(
            "Unknown permission settings target {target:?}; expected \"input-monitoring\" or \"accessibility\"."
        )),
    }
}

pub(crate) fn validate_external_url(raw: &str) -> Result<&str, String> {
    if raw.len() > MAX_EXTERNAL_URL_LEN {
        return Err("External URL exceeds maximum allowed length.".to_string());
    }
    if raw.chars().any(|ch| {
        ch.is_control() || ch.is_whitespace() || matches!(ch, '"' | '<' | '>' | '\\' | '`')
    }) {
        return Err(
            "External URL contains forbidden whitespace, control, or delimiter characters."
                .to_string(),
        );
    }
    let Some(rest) = raw.strip_prefix("https://") else {
        return Err("Only https:// URLs are allowed.".to_string());
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.starts_with('.') || authority.contains('@') {
        return Err("External URL must include a valid HTTPS host.".to_string());
    }
    Ok(raw)
}

#[tauri::command]
pub(crate) fn check_permissions() -> PermissionStatus {
    #[cfg(target_os = "macos")]
    {
        // SAFETY: Both C APIs take no pointers and query process trust flags.
        let input_monitoring = unsafe { CGPreflightListenEventAccess() };
        let accessibility = unsafe { AXIsProcessTrusted() != 0 };
        PermissionStatus {
            input_monitoring,
            accessibility,
            platform: current_platform(),
            supported: true,
            wayland_session: false,
            // Listen-only CGEventTap requires Input Monitoring; Accessibility is optional.
            accessibility_required: false,
        }
    }

    #[cfg(not(target_os = "macos"))]
    {
        let wayland_session = is_wayland_session();
        let supported = cfg!(any(target_os = "windows", target_os = "linux")) && !wayland_session;
        PermissionStatus {
            input_monitoring: !wayland_session,
            accessibility: true,
            platform: current_platform(),
            supported,
            wayland_session,
            accessibility_required: false,
        }
    }
}

#[tauri::command]
pub(crate) fn request_permissions() -> PermissionStatus {
    #[cfg(target_os = "macos")]
    {
        // SAFETY: `CGRequestListenEventAccess` prompts/registers Input Monitoring,
        // and `prompt_accessibility_permission` calls `AXIsProcessTrustedWithOptions`
        // with `kAXTrustedCheckOptionPrompt = true` so Accessibility also prompts.
        let input_monitoring = unsafe { CGRequestListenEventAccess() };
        let accessibility = prompt_accessibility_permission();
        PermissionStatus {
            input_monitoring,
            accessibility,
            platform: current_platform(),
            supported: true,
            wayland_session: false,
            accessibility_required: false,
        }
    }

    #[cfg(not(target_os = "macos"))]
    {
        check_permissions()
    }
}

#[tauri::command]
pub(crate) async fn open_permission_settings(target: String) -> Result<(), String> {
    let url = resolve_permission_settings_url(&target)?;

    #[cfg(target_os = "macos")]
    {
        let target_owned = target;
        tauri::async_runtime::spawn_blocking(move || {
            let status = Command::new("open")
                .arg(url)
                .status()
                .map_err(|error| format!("Could not launch System Settings: {error}"))?;

            if !status.success() {
                return Err(format!(
                    "System Settings exited with status {status} while opening {target_owned}."
                ));
            }
            Ok(())
        })
        .await
        .map_err(|error| format!("Could not join System Settings launcher task: {error}"))?
    }

    #[cfg(not(target_os = "macos"))]
    {
        let _ = url;
        Err(format!(
            "Opening OS permission settings is not supported on {}.",
            current_platform()
        ))
    }
}

#[tauri::command]
pub(crate) async fn open_external_url(url: String) -> Result<(), String> {
    let validated = validate_external_url(&url)?.to_string();

    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(target_os = "macos")]
        let status = Command::new("open").arg(&validated).status();

        #[cfg(target_os = "linux")]
        let status = Command::new("xdg-open").arg(&validated).status();

        #[cfg(target_os = "windows")]
        let status = Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", &validated])
            .status();

        #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
        let status: std::io::Result<std::process::ExitStatus> = Err(std::io::Error::new(
            std::io::ErrorKind::Unsupported,
            "Opening external URLs is not supported on this platform",
        ));

        let exit = status.map_err(|error| format!("Could not open URL: {error}"))?;
        if !exit.success() {
            return Err(format!("OS browser launcher exited with status {exit}."));
        }
        Ok(())
    })
    .await
    .map_err(|error| format!("Could not join external URL launcher task: {error}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permission_status_serializes_as_camel_case() {
        let status = PermissionStatus {
            input_monitoring: true,
            accessibility: false,
            platform: "macos",
            supported: true,
            wayland_session: false,
            accessibility_required: false,
        };
        let value = serde_json::to_value(status).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "inputMonitoring": true,
                "accessibility": false,
                "platform": "macos",
                "supported": true,
                "waylandSession": false,
                "accessibilityRequired": false
            })
        );
    }

    #[test]
    fn resolves_valid_macos_permission_urls() {
        assert_eq!(
            resolve_permission_settings_url("input-monitoring").unwrap(),
            "x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent"
        );
        assert_eq!(
            resolve_permission_settings_url("accessibility").unwrap(),
            "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
        );
    }

    #[test]
    fn rejects_unknown_permission_targets() {
        assert!(resolve_permission_settings_url("").is_err());
        assert!(resolve_permission_settings_url("screen-recording").is_err());
        assert!(resolve_permission_settings_url("../accessibility").is_err());
    }

    #[test]
    fn detects_wayland_environment_variables() {
        assert!(is_wayland_env(Some("wayland"), None));
        assert!(is_wayland_env(Some("Wayland"), None));
        assert!(is_wayland_env(Some("x11"), Some("wayland-0")));
        assert!(is_wayland_env(None, Some("wayland-1")));
        assert!(!is_wayland_env(Some("x11"), None));
        assert!(!is_wayland_env(Some("x11"), Some("   ")));
        assert!(!is_wayland_env(None, None));
    }

    #[test]
    fn external_url_allowlist_accepts_https_and_rejects_unsafe_schemes() {
        assert_eq!(
            validate_external_url("https://github.com/livghit/Keytastrophe").unwrap(),
            "https://github.com/livghit/Keytastrophe"
        );
        assert!(
            validate_external_url(
                "https://livghit.github.io/Keytastrophe/?theme=dracula&mode=hud#preview"
            )
            .is_ok()
        );

        for rejected in [
            "",
            "http://github.com/livghit/Keytastrophe",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "data:text/html,hi",
            "https://",
            "https:///path",
            "https://user@evil.example",
            "https://github.com/a b",
            "https://github.com/\nfoo",
            "https://github.com/\u{0007}",
            "https://github.com/\"quote\"",
            "https://github.com/<script>",
            "https://github.com/a\\b",
            "https://github.com/`id`",
        ] {
            assert!(
                validate_external_url(rejected).is_err(),
                "expected URL {rejected:?} to be rejected"
            );
        }

        let oversized = format!("https://example.com/{}", "a".repeat(MAX_EXTERNAL_URL_LEN));
        assert!(validate_external_url(&oversized).is_err());
    }

    #[test]
    fn check_permissions_reports_known_platform_and_optional_accessibility() {
        let status = check_permissions();
        assert!(matches!(status.platform, "macos" | "windows" | "linux"));
        assert!(!status.accessibility_required);
    }
}
