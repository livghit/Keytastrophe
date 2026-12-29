//! Single-file custom theme storage, validation, CSS sanitization, and
//! live folder watching for `<app_config_dir>/themes/<id>.json`.

use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    process::Command,
    sync::Mutex,
    time::{Duration, SystemTime},
};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};

use crate::keystroke::log;

pub(crate) const THEMES_CHANGED_EVENT: &str = "themes-changed";
pub(crate) const MAX_THEME_FILE_BYTES: usize = 64 * 1024;

pub(crate) const BUILTIN_THEME_IDS: &[&str] = &[
    "glass-dark",
    "glass-light",
    "catppuccin-mocha",
    "catppuccin-latte",
    "tokyo-night",
    "tokyo-night-day",
    "dracula",
    "nord",
    "gruvbox-dark",
    "gruvbox-light",
    "one-dark",
    "solarized-dark",
    "solarized-light",
    "rose-pine",
    "rose-pine-dawn",
    "kanagawa",
    "monokai",
    "github-dark",
    "github-light",
    "everforest-dark",
];

pub(crate) fn is_builtin_theme_id(id: &str) -> bool {
    BUILTIN_THEME_IDS.contains(&id)
}

const MAX_THEME_ID_LEN: usize = 48;
const MAX_THEME_NAME_CHARS: usize = 64;
const WATCHER_POLL_INTERVAL: Duration = Duration::from_millis(750);

const REQUIRED_PALETTE_KEYS: [&str; 8] = [
    "bg",
    "surface",
    "fg",
    "fgMuted",
    "accent",
    "accentSecondary",
    "border",
    "danger",
];

type DirFingerprint = BTreeMap<String, (u64, Option<SystemTime>)>;

static LAST_FINGERPRINT: Mutex<Option<DirFingerprint>> = Mutex::new(None);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CustomThemeFile {
    pub(crate) id: String,
    pub(crate) file_name: String,
    pub(crate) file_path: String,
    pub(crate) raw_json: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CustomThemeDiagnostic {
    pub(crate) file_name: String,
    pub(crate) file_path: String,
    pub(crate) error: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CustomThemesSnapshot {
    pub(crate) themes_dir: String,
    pub(crate) themes: Vec<CustomThemeFile>,
    pub(crate) errors: Vec<CustomThemeDiagnostic>,
}

/// Validates a kebab-case theme identifier (`^[a-z0-9][a-z0-9-]{0,47}$`).
/// This rejects path separators, dots, whitespace, uppercase, and traversal.
pub(crate) fn is_valid_theme_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    if bytes.is_empty() || bytes.len() > MAX_THEME_ID_LEN {
        return false;
    }

    let first_ok = matches!(bytes[0], b'a'..=b'z' | b'0'..=b'9');
    let rest_ok = bytes[1..]
        .iter()
        .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-'));
    first_ok && rest_ok
}

fn contains_keyword_followed_by(lower: &str, keyword: &str, expected: char) -> bool {
    let mut rest = lower;
    while let Some(idx) = rest.find(keyword) {
        let after = &rest[idx + keyword.len()..];
        if after.trim_start().starts_with(expected) {
            return true;
        }
        rest = after;
    }
    false
}

fn validate_safe_css_value(field_path: &str, value: &str) -> Result<(), String> {
    if value.chars().any(|c| c.is_ascii_control()) {
        return Err(format!(
            "Theme field '{field_path}' contains forbidden control characters."
        ));
    }

    for forbidden in [";", "{", "}", "</"] {
        if value.contains(forbidden) {
            return Err(format!(
                "Theme field '{field_path}' contains forbidden CSS token '{forbidden}'."
            ));
        }
    }

    let lower = value.to_ascii_lowercase();
    if lower.contains("@import") {
        return Err(format!(
            "Theme field '{field_path}' contains forbidden CSS construct '@import'."
        ));
    }

    for (keyword, delimiter, label) in [
        ("url", '(', "url("),
        ("expression", '(', "expression("),
        ("javascript", ':', "javascript:"),
    ] {
        if contains_keyword_followed_by(&lower, keyword, delimiter) {
            return Err(format!(
                "Theme field '{field_path}' contains forbidden CSS construct '{label}'."
            ));
        }
    }

    Ok(())
}

fn validate_metadata_string(field_path: &str, value: &str) -> Result<(), String> {
    if value.chars().any(|c| c.is_ascii_control()) {
        return Err(format!(
            "Theme field '{field_path}' contains forbidden control characters."
        ));
    }
    if value.contains("</") {
        return Err(format!(
            "Theme field '{field_path}' contains forbidden sequence '</'."
        ));
    }
    Ok(())
}

fn sanitize_token_tree(field_path: &str, value: &Value) -> Result<(), String> {
    match value {
        Value::String(text) => validate_safe_css_value(field_path, text),
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                sanitize_token_tree(&format!("{field_path}[{index}]"), item)?;
            }
            Ok(())
        }
        Value::Object(map) => {
            for (key, nested) in map {
                sanitize_token_tree(&format!("{field_path}.{key}"), nested)?;
            }
            Ok(())
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => Ok(()),
    }
}

fn sanitize_metadata_tree(field_path: &str, value: &Value) -> Result<(), String> {
    match value {
        Value::String(text) => validate_metadata_string(field_path, text),
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                sanitize_metadata_tree(&format!("{field_path}[{index}]"), item)?;
            }
            Ok(())
        }
        Value::Object(map) => {
            for (key, nested) in map {
                sanitize_metadata_tree(&format!("{field_path}.{key}"), nested)?;
            }
            Ok(())
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => Ok(()),
    }
}

/// Validates a single-file custom theme JSON document against the v1 schema
/// and recursively enforces CSS safety on all token string values.
pub(crate) fn validate_theme_json(
    expected_id: Option<&str>,
    raw_json: &str,
) -> Result<String, String> {
    if raw_json.len() > MAX_THEME_FILE_BYTES {
        return Err(format!(
            "Theme file exceeds the maximum allowed size of {} KB.",
            MAX_THEME_FILE_BYTES / 1024
        ));
    }

    let parsed: Value =
        serde_json::from_str(raw_json).map_err(|error| format!("Invalid JSON: {error}"))?;

    let root = parsed
        .as_object()
        .ok_or_else(|| "Theme JSON must be a top-level object.".to_string())?;

    let schema_version = root.get("schemaVersion").and_then(Value::as_u64);
    if schema_version != Some(1) {
        return Err("Theme must specify \"schemaVersion\": 1.".to_string());
    }

    let id = root
        .get("id")
        .and_then(Value::as_str)
        .ok_or_else(|| "Theme is missing required string field 'id'.".to_string())?;
    if !is_valid_theme_id(id) {
        return Err(format!(
            "Theme id '{id}' must match ^[a-z0-9][a-z0-9-]{{0,47}}$."
        ));
    }
    if let Some(expected) = expected_id
        && id != expected
    {
        return Err(format!(
            "Theme id '{id}' must match expected id '{expected}'."
        ));
    }

    let name = root
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| "Theme is missing required string field 'name'.".to_string())?;
    let trimmed_name = name.trim();
    if trimmed_name.is_empty() || trimmed_name.chars().count() > MAX_THEME_NAME_CHARS {
        return Err(format!(
            "Theme name must be between 1 and {MAX_THEME_NAME_CHARS} characters."
        ));
    }
    validate_metadata_string("name", name)?;

    let appearance = root
        .get("appearance")
        .and_then(Value::as_str)
        .ok_or_else(|| "Theme is missing required string field 'appearance'.".to_string())?;
    if !matches!(appearance, "light" | "dark") {
        return Err(format!(
            "Theme appearance '{appearance}' must be \"light\" or \"dark\"."
        ));
    }

    if let Some(pair_id_val) = root.get("pairId")
        && !pair_id_val.is_null()
    {
        let pair_id = pair_id_val
            .as_str()
            .ok_or_else(|| "Theme field 'pairId' must be a string.".to_string())?;
        if !is_valid_theme_id(pair_id) {
            return Err(format!(
                "Theme pairId '{pair_id}' must match ^[a-z0-9][a-z0-9-]{{0,47}}$."
            ));
        }
    }

    let palette = root
        .get("palette")
        .and_then(Value::as_object)
        .ok_or_else(|| "Theme is missing required object field 'palette'.".to_string())?;
    for required_key in REQUIRED_PALETTE_KEYS {
        let value = palette
            .get(required_key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| format!("Theme palette is missing required color '{required_key}'."))?;
        validate_safe_css_value(&format!("palette.{required_key}"), value)?;
    }

    for section in ["hud", "keycap", "typography", "ui"] {
        if let Some(value) = root.get(section)
            && !value.is_null()
            && !value.is_object()
        {
            return Err(format!("Theme field '{section}' must be an object."));
        }
    }

    if let Some(surface_mode_val) = root
        .get("hud")
        .and_then(Value::as_object)
        .and_then(|hud| hud.get("surfaceMode"))
        && !surface_mode_val.is_null()
    {
        let surface_mode = surface_mode_val
            .as_str()
            .ok_or_else(|| "Theme field 'hud.surfaceMode' must be a string.".to_string())?;
        if !matches!(surface_mode, "native-glass" | "translucent" | "solid") {
            return Err(format!(
                "Theme field 'hud.surfaceMode' has invalid value '{surface_mode}'."
            ));
        }
    }

    for (key, value) in root {
        match key.as_str() {
            "schemaVersion" | "id" | "name" | "appearance" | "pairId" => {}
            "$schema" | "author" | "description" | "family" | "tags" => {
                sanitize_metadata_tree(key, value)?;
            }
            _ => {
                sanitize_token_tree(key, value)?;
            }
        }
    }

    Ok(id.to_string())
}

fn themes_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_config_dir()
        .map(|dir| dir.join("themes"))
        .map_err(|error| format!("Could not resolve themes directory: {error}"))
}

fn list_themes_in_dir(dir: &Path) -> Result<CustomThemesSnapshot, String> {
    let themes_dir_str = dir.to_string_lossy().into_owned();
    if !dir.exists() {
        return Ok(CustomThemesSnapshot {
            themes_dir: themes_dir_str,
            themes: Vec::new(),
            errors: Vec::new(),
        });
    }

    let entries = fs::read_dir(dir)
        .map_err(|error| format!("Could not read themes directory {}: {error}", dir.display()))?;

    let mut json_files: Vec<(String, PathBuf)> = Vec::new();
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                log(format!("skipping unreadable theme entry: {error}"));
                continue;
            }
        };
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if file_name.starts_with('.') || path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        json_files.push((file_name.to_string(), path));
    }

    json_files.sort_by(|a, b| a.0.cmp(&b.0));

    let mut themes = Vec::new();
    let mut errors = Vec::new();

    for (file_name, path) in json_files {
        let file_path = path.to_string_lossy().into_owned();
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");

        if !is_valid_theme_id(stem) {
            errors.push(CustomThemeDiagnostic {
                file_name,
                file_path,
                error: format!("Filename stem '{stem}' must match ^[a-z0-9][a-z0-9-]{{0,47}}$."),
            });
            continue;
        }

        match fs::metadata(&path) {
            Ok(meta) if meta.len() > MAX_THEME_FILE_BYTES as u64 => {
                errors.push(CustomThemeDiagnostic {
                    file_name,
                    file_path,
                    error: format!(
                        "Theme file exceeds the maximum allowed size of {} KB.",
                        MAX_THEME_FILE_BYTES / 1024
                    ),
                });
                continue;
            }
            Err(error) => {
                errors.push(CustomThemeDiagnostic {
                    file_name,
                    file_path,
                    error: format!("Could not inspect theme file: {error}"),
                });
                continue;
            }
            Ok(_) => {}
        }

        let raw_json = match fs::read_to_string(&path) {
            Ok(contents) => contents,
            Err(error) => {
                errors.push(CustomThemeDiagnostic {
                    file_name,
                    file_path,
                    error: format!("Could not read theme file: {error}"),
                });
                continue;
            }
        };

        match validate_theme_json(Some(stem), &raw_json) {
            Ok(id) => themes.push(CustomThemeFile {
                id,
                file_name,
                file_path,
                raw_json,
            }),
            Err(error) => errors.push(CustomThemeDiagnostic {
                file_name,
                file_path,
                error,
            }),
        }
    }

    Ok(CustomThemesSnapshot {
        themes_dir: themes_dir_str,
        themes,
        errors,
    })
}

fn save_theme_in_dir(dir: &Path, id: &str, raw_json: &str) -> Result<CustomThemeFile, String> {
    if !is_valid_theme_id(id) {
        return Err(format!(
            "Theme id '{id}' must match ^[a-z0-9][a-z0-9-]{{0,47}}$."
        ));
    }

    validate_theme_json(Some(id), raw_json)?;

    fs::create_dir_all(dir).map_err(|error| {
        format!(
            "Could not create themes directory {}: {error}",
            dir.display()
        )
    })?;

    let file_name = format!("{id}.json");
    let target_path = dir.join(&file_name);
    let temp_path = dir.join(format!(".{id}.json.tmp"));

    fs::write(&temp_path, raw_json.as_bytes())
        .map_err(|error| format!("Could not write temporary theme file: {error}"))?;

    if let Err(error) = fs::rename(&temp_path, &target_path) {
        let _ = fs::remove_file(&temp_path);
        return Err(format!(
            "Could not finalize theme file {}: {error}",
            target_path.display()
        ));
    }

    Ok(CustomThemeFile {
        id: id.to_string(),
        file_name,
        file_path: target_path.to_string_lossy().into_owned(),
        raw_json: raw_json.to_string(),
    })
}

fn delete_theme_in_dir(dir: &Path, id: &str) -> Result<bool, String> {
    if !is_valid_theme_id(id) {
        return Err(format!(
            "Theme id '{id}' must match ^[a-z0-9][a-z0-9-]{{0,47}}$."
        ));
    }

    let target_path = dir.join(format!("{id}.json"));
    match fs::remove_file(&target_path) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(format!(
            "Could not delete theme file {}: {error}",
            target_path.display()
        )),
    }
}

fn directory_fingerprint(dir: &Path) -> DirFingerprint {
    let mut snapshot = BTreeMap::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return snapshot;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if file_name.starts_with('.') || path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        if let Ok(meta) = entry.metadata() {
            snapshot.insert(file_name.to_string(), (meta.len(), meta.modified().ok()));
        }
    }

    snapshot
}

fn update_recorded_fingerprint(dir: &Path) {
    let next = directory_fingerprint(dir);
    let mut guard = LAST_FINGERPRINT
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *guard = Some(next);
}

/// Polls `<app_config_dir>/themes/` on a lightweight background thread and
/// broadcasts `"themes-changed"` whenever external `.json` edits occur.
pub(crate) fn start_themes_watcher(app: AppHandle) {
    let Ok(dir) = themes_dir(&app) else {
        return;
    };

    update_recorded_fingerprint(&dir);

    let spawn_result = std::thread::Builder::new()
        .name("themes-watcher".into())
        .spawn(move || {
            loop {
                std::thread::sleep(WATCHER_POLL_INTERVAL);
                let current = directory_fingerprint(&dir);

                let changed = {
                    let mut guard = LAST_FINGERPRINT
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    match guard.as_ref() {
                        Some(previous) if previous == &current => false,
                        _ => {
                            *guard = Some(current);
                            true
                        }
                    }
                };

                if changed && let Err(error) = app.emit(THEMES_CHANGED_EVENT, ()) {
                    log(format!("could not broadcast theme changes: {error}"));
                }
            }
        });

    if let Err(error) = spawn_result {
        log(format!("could not start themes watcher: {error}"));
    }
}

pub(crate) fn open_themes_folder_in_os(app: &AppHandle) -> Result<String, String> {
    let dir = themes_dir(app)?;
    fs::create_dir_all(&dir).map_err(|error| {
        format!(
            "Could not create themes directory {}: {error}",
            dir.display()
        )
    })?;

    #[cfg(target_os = "macos")]
    let spawn = Command::new("open").arg(&dir).spawn();
    #[cfg(target_os = "windows")]
    let spawn = Command::new("explorer").arg(&dir).spawn();
    #[cfg(target_os = "linux")]
    let spawn = Command::new("xdg-open").arg(&dir).spawn();
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    let spawn: io::Result<std::process::Child> = Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "Opening folders is not supported on this platform",
    ));

    spawn.map_err(|error| format!("Could not open themes folder {}: {error}", dir.display()))?;
    Ok(dir.to_string_lossy().into_owned())
}

#[tauri::command]
pub(crate) fn list_custom_themes(app: AppHandle) -> Result<CustomThemesSnapshot, String> {
    let dir = themes_dir(&app)?;
    list_themes_in_dir(&dir)
}

#[tauri::command]
pub(crate) fn save_custom_theme(
    app: AppHandle,
    id: String,
    raw_json: String,
) -> Result<CustomThemeFile, String> {
    let dir = themes_dir(&app)?;
    let saved = save_theme_in_dir(&dir, &id, &raw_json)?;
    update_recorded_fingerprint(&dir);

    if let Err(error) = app.emit(THEMES_CHANGED_EVENT, ()) {
        log(format!("could not broadcast theme changes: {error}"));
    }

    Ok(saved)
}

#[tauri::command]
pub(crate) fn delete_custom_theme(app: AppHandle, id: String) -> Result<(), String> {
    let dir = themes_dir(&app)?;
    delete_theme_in_dir(&dir, &id)?;
    update_recorded_fingerprint(&dir);

    if !is_builtin_theme_id(&id) {
        crate::settings::handle_deleted_theme(&app, &id)?;
    }

    if let Err(error) = app.emit(THEMES_CHANGED_EVENT, ()) {
        log(format!("could not broadcast theme changes: {error}"));
    }

    Ok(())
}

#[tauri::command]
pub(crate) fn open_themes_folder(app: AppHandle) -> Result<String, String> {
    open_themes_folder_in_os(&app)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_themes_dir() -> PathBuf {
        let n = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "keytastrophe-themes-test-{}-{n}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn sample_theme_json(id: &str) -> String {
        format!(
            r##"{{
  "$schema": "https://example.com/theme.schema.json",
  "schemaVersion": 1,
  "id": "{id}",
  "name": "Cyber Dusk",
  "author": "Test Author",
  "description": "High contrast; easy on the eyes",
  "appearance": "dark",
  "palette": {{
    "bg": "#11131a",
    "surface": "#1c2030",
    "fg": "#eef2ff",
    "fgMuted": "#98a2c4",
    "accent": "#7aa2f7",
    "accentSecondary": "#bb9af7",
    "border": "rgba(255, 255, 255, 0.14)",
    "danger": "#f7768e"
  }},
  "hud": {{
    "surfaceMode": "translucent",
    "radius": "22px"
  }}
}}"##
        )
    }

    #[test]
    fn validates_theme_id_and_rejects_traversal() {
        assert!(is_valid_theme_id("a"));
        assert!(is_valid_theme_id("cyber-dusk-2026"));
        assert!(is_valid_theme_id(&"a".repeat(48)));

        assert!(!is_valid_theme_id(""));
        assert!(!is_valid_theme_id(&"a".repeat(49)));
        assert!(!is_valid_theme_id("-leading-dash"));
        assert!(!is_valid_theme_id("UpperCase"));
        assert!(!is_valid_theme_id("../escape"));
        assert!(!is_valid_theme_id("sub/dir"));
        assert!(!is_valid_theme_id("sub\\dir"));
        assert!(!is_valid_theme_id("bad.json"));
        assert!(!is_valid_theme_id("has space"));
    }

    #[test]
    fn rejects_oversized_theme_json() {
        let padding = "a".repeat(MAX_THEME_FILE_BYTES + 10);
        let raw = format!(
            r#"{{"schemaVersion":1,"id":"big","name":"Big","appearance":"dark","description":"{padding}"}}"#
        );
        let err = validate_theme_json(Some("big"), &raw).unwrap_err();
        assert!(err.contains("maximum allowed size"));
    }

    #[test]
    fn rejects_css_injection_vectors() {
        let cases = [
            ("semicolon", r##""#111; background: red""##),
            ("braces", r##""#111 } body { display:none""##),
            ("url", r##""url(https://evil.example/a.png)""##),
            ("url_mixed_case", r##""UrL(data:image/svg+xml,x)""##),
            ("url_whitespace", r##""url (https://evil)""##),
            ("url_after_safe_word", r##""curl url   (https://evil)""##),
            ("expression", r##""expression(alert(1))""##),
            ("expression_whitespace", r##""expression (1+1)""##),
            ("javascript", r##""javascript:alert(1)""##),
            ("javascript_mixed_case", r##""JaVaScRiPt:alert(1)""##),
            ("javascript_whitespace", r##""javascript :void(0)""##),
            ("at_import", r##""@import 'evil.css'""##),
            ("closing_tag", r##""#111</style><script>""##),
            ("control_char", r##""#111\u0007""##),
        ];

        for (label, malicious_bg) in cases {
            let expected = format!("bad-{}", label.replace('_', "-"));
            let raw = format!(
                r##"{{
  "schemaVersion": 1,
  "id": "{expected}",
  "name": "Bad Theme",
  "appearance": "dark",
  "palette": {{
    "bg": {malicious_bg},
    "surface": "#1c2030",
    "fg": "#eef2ff",
    "fgMuted": "#98a2c4",
    "accent": "#7aa2f7",
    "accentSecondary": "#bb9af7",
    "border": "#333",
    "danger": "#f7768e"
  }}
}}"##
            );
            assert!(
                validate_theme_json(Some(&expected), &raw).is_err(),
                "expected CSS injection case '{label}' to be rejected"
            );
        }
    }

    #[test]
    fn rejects_nested_css_injection_in_optional_sections() {
        let raw = r##"{
  "schemaVersion": 1,
  "id": "nested-bad",
  "name": "Nested Bad",
  "appearance": "dark",
  "palette": {
    "bg": "#111",
    "surface": "#222",
    "fg": "#fff",
    "fgMuted": "#aaa",
    "accent": "#0af",
    "accentSecondary": "#fa0",
    "border": "#333",
    "danger": "#f00"
  },
  "keycap": {
    "modifier": {
      "bg": "url(https://attacker.example/x)"
    }
  }
}"##;
        let err = validate_theme_json(Some("nested-bad"), raw).unwrap_err();
        assert!(err.contains("keycap.modifier.bg"));
    }

    #[test]
    fn reports_malformed_json_and_id_mismatch_diagnostics() {
        let dir = temp_themes_dir();
        fs::create_dir_all(&dir).unwrap();

        fs::write(dir.join("broken.json"), "{ not valid json").unwrap();
        fs::write(dir.join("mismatch.json"), sample_theme_json("other-id")).unwrap();
        fs::write(dir.join("Invalid Name.json"), sample_theme_json("valid-id")).unwrap();
        fs::write(dir.join("ignored.txt"), "not a theme").unwrap();
        fs::write(dir.join(".hidden.json"), "{}").unwrap();
        save_theme_in_dir(&dir, "cyber-dusk", &sample_theme_json("cyber-dusk")).unwrap();

        let snapshot = list_themes_in_dir(&dir).unwrap();
        assert_eq!(snapshot.themes.len(), 1);
        assert_eq!(snapshot.themes[0].id, "cyber-dusk");
        assert_eq!(snapshot.errors.len(), 3);
        assert!(
            snapshot
                .errors
                .iter()
                .any(|e| e.file_name == "broken.json" && e.error.contains("Invalid JSON"))
        );
        assert!(
            snapshot
                .errors
                .iter()
                .any(|e| e.file_name == "mismatch.json" && e.error.contains("must match"))
        );
        assert!(
            snapshot
                .errors
                .iter()
                .any(|e| e.file_name == "Invalid Name.json")
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_list_and_delete_roundtrip() {
        let dir = temp_themes_dir();
        let raw = sample_theme_json("midnight-oil");

        let saved = save_theme_in_dir(&dir, "midnight-oil", &raw).unwrap();
        assert_eq!(saved.id, "midnight-oil");
        assert_eq!(saved.file_name, "midnight-oil.json");
        assert_eq!(saved.raw_json, raw);

        let listed = list_themes_in_dir(&dir).unwrap();
        assert_eq!(listed.themes.len(), 1);
        assert!(listed.errors.is_empty());
        assert_eq!(listed.themes[0].raw_json, raw);

        assert!(delete_theme_in_dir(&dir, "midnight-oil").unwrap());
        assert!(!delete_theme_in_dir(&dir, "midnight-oil").unwrap());
        assert!(delete_theme_in_dir(&dir, "../escape").is_err());

        let after_delete = list_themes_in_dir(&dir).unwrap();
        assert!(after_delete.themes.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn allows_safe_css_values_containing_keyword_substrings() {
        assert!(
            validate_safe_css_value("typography.fontFamily", "\"Curlz MT\", sans-serif").is_ok()
        );
        assert!(validate_safe_css_value("palette.border", "rgba(255, 255, 255, 0.14)").is_ok());
    }

    #[test]
    fn builtin_theme_ids_cover_all_20_builtins_and_skip_delete_fallback() {
        assert_eq!(BUILTIN_THEME_IDS.len(), 20);
        for &id in BUILTIN_THEME_IDS {
            assert!(is_valid_theme_id(id), "invalid builtin theme id '{id}'");
            assert!(is_builtin_theme_id(id));
        }
        assert!(!is_builtin_theme_id("midnight-oil"));
        assert!(!is_builtin_theme_id("custom-dracula"));

        // Verify parity with `src/themes/builtin/*.json` when running inside the repo.
        let builtin_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/themes/builtin");
        if builtin_dir.is_dir() {
            let mut file_ids: Vec<String> = fs::read_dir(&builtin_dir)
                .unwrap()
                .flatten()
                .filter_map(|entry| {
                    let path = entry.path();
                    if path.extension().and_then(|e| e.to_str()) == Some("json") {
                        path.file_stem().and_then(|s| s.to_str()).map(String::from)
                    } else {
                        None
                    }
                })
                .collect();
            file_ids.sort();

            let mut expected: Vec<String> =
                BUILTIN_THEME_IDS.iter().map(|s| (*s).to_string()).collect();
            expected.sort();
            assert_eq!(file_ids, expected);
        }

        // Deleting a custom override file for a built-in ID deletes the override on disk,
        // while `!is_builtin_theme_id` prevents resetting user settings back to Liquid Glass.
        let dir = temp_themes_dir();
        let override_json = sample_theme_json("dracula");
        save_theme_in_dir(&dir, "dracula", &override_json).unwrap();
        assert!(delete_theme_in_dir(&dir, "dracula").unwrap());
        assert!(is_builtin_theme_id("dracula"));

        let _ = fs::remove_dir_all(&dir);
    }
}
