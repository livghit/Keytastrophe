//! Cross-platform OS permission checks, prompts, and System Settings links.

use serde::Serialize;

const MACOS_INPUT_MONITORING_URL: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_ListenEvent";
const MACOS_ACCESSIBILITY_URL: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility";

#[cfg(target_os = "macos")]
#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> u8;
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

fn resolve_permission_settings_url(target: &str) -> Result<&'static str, String> {
    match target {
        "input-monitoring" => Ok(MACOS_INPUT_MONITORING_URL),
        "accessibility" => Ok(MACOS_ACCESSIBILITY_URL),
        _ => Err(format!(
            "Unknown permission settings target {target:?}; expected \"input-monitoring\" or \"accessibility\"."
        )),
    }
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
        }
    }

    #[cfg(not(target_os = "macos"))]
    {
        PermissionStatus {
            input_monitoring: true,
            accessibility: true,
            platform: current_platform(),
        }
    }
}

#[tauri::command]
pub(crate) fn request_permissions() -> PermissionStatus {
    #[cfg(target_os = "macos")]
    {
        // SAFETY: Both C APIs take no pointers; CGRequestListenEventAccess
        // registers the app / prompts when Input Monitoring is not yet granted.
        let input_monitoring = unsafe { CGRequestListenEventAccess() };
        let accessibility = unsafe { AXIsProcessTrusted() != 0 };
        PermissionStatus {
            input_monitoring,
            accessibility,
            platform: current_platform(),
        }
    }

    #[cfg(not(target_os = "macos"))]
    {
        PermissionStatus {
            input_monitoring: true,
            accessibility: true,
            platform: current_platform(),
        }
    }
}

#[tauri::command]
pub(crate) fn open_permission_settings(target: String) -> Result<(), String> {
    let url = resolve_permission_settings_url(&target)?;

    #[cfg(target_os = "macos")]
    {
        let status = std::process::Command::new("open")
            .arg(url)
            .status()
            .map_err(|error| format!("Could not launch System Settings: {error}"))?;

        if !status.success() {
            return Err(format!(
                "System Settings exited with status {status} while opening {target}."
            ));
        }
        Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permission_status_serializes_as_camel_case() {
        let status = PermissionStatus {
            input_monitoring: true,
            accessibility: false,
            platform: "macos",
        };
        let value = serde_json::to_value(status).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "inputMonitoring": true,
                "accessibility": false,
                "platform": "macos"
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
    fn check_permissions_reports_known_platform() {
        let status = check_permissions();
        assert!(matches!(status.platform, "macos" | "windows" | "linux"));
    }
}
