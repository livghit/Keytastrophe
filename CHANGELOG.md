# Changelog

All notable changes to **Keytastrophe** are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [1.0.0] - 2026-12-29

### Added

- **Single-file theme engine & 20 built-in color schemes**: Schema-validated single-file JSON themes (`schemaVersion: 1`, `src/themes/theme.schema.json`), auto-discovered from `src/themes/builtin/*.json`. Every HUD, keycap, typography, and UI token derives automatically from an 8-color `palette` + `appearance`, with optional fine-grained `hud`, `keycap`, `typography`, and `ui` overrides.
  - Built-in themes: *Liquid Glass Dark/Light*, *Catppuccin Mocha/Latte*, *Tokyo Night/Day*, *GitHub Dark/Light*, *Gruvbox Dark/Light*, *Rosé Pine/Dawn*, *Solarized Dark/Light*, *Dracula*, *Nord*, *One Dark*, *Kanagawa*, *Monokai*, and *Everforest Dark*.
- **Custom themes with live hot-reload**: Drop any `<id>.json` file into `<app_config_dir>/themes/` (monitored automatically by a background watcher emitting `themes-changed`), import or drag-and-drop `.json` files in Settings, or build themes in the integrated Visual + JSON Theme Editor with a live mini-HUD preview. Includes the starter template [`themes/template.theme.json`](themes/template.theme.json).
- **Follow System Appearance**: Automatic OS light/dark theme switching with independent Light and Dark theme slots and one-click pairing for matched theme families.
- **Floating HUD customization & smart capture**:
  - Three HUD surface modes (`native-glass`, `translucent`, `solid`) bridging native macOS Liquid Glass / Windows Acrylic and custom painted frosted/solid surfaces.
  - Three HUD sizes (`Compact`, `Medium`, `Large`), 3–10 visible keycaps, adjustable HUD opacity (`40%–100%`), 6 screen position presets (`top/bottom` × `left/center/right`), multi-monitor drag position persistence, and **Lock HUD (Click-Through)** mode.
  - Smart repeat collapsing (`×N` badge on rapid consecutive presses), auto-clear inactivity timer (`Never`, `1.5s`, `3s`, `5s`, `10s`), toggleable modifier display, and cross-platform keycap label styles (`Auto`, `Symbols`, `Text`).
  - Distinct visual treatments for modifier, action, function (`F1`–`F20`), and character keycaps with subtle highlight on the newest keystroke.
- **Settings window overhaul**: Resizable, fully themed 4-tab Settings window (**Themes**, **HUD**, **General & Capture**, **About**) featuring a live interactive mini-HUD preview, custom accessible controls, dismissible error banner with retry recovery, and two-step Reset All Settings confirmation.
- **Menu bar / system tray enhancements**: Added **Lock HUD (Click-Through)** toggle, **Open Themes Folder** shortcut, and dynamic status tooltips (`Paused`, `Locked`).
- **macOS permissions helper**: Native Input Monitoring (`CGPreflightListenEventAccess` / `CGRequestListenEventAccess`) and Accessibility (`AXIsProcessTrusted`) status checks, one-click permission prompt, and direct System Settings shortcuts inside Settings.
- **Automated testing & release metadata**: Added frontend (`bun test`) and Rust (`cargo test`) unit test suites, plus v1.0.0 Tauri bundle metadata and an LTO-optimized release profile.

### Changed

- Upgraded persisted configuration (`settings.json`) to `schemaVersion: 1` (camelCase JSON) with strict validation/clamping, atomic temp-file-and-rename saves, and automatic migration from legacy `{ "key_count": N }` files.
- Switched pause checks on the keystroke listener thread to a lock-free `AtomicBool`.
- Added a minimum opacity floor for aged keycaps (preventing oldest keys from fading out at 7–10 keys) and switched the leading-edge fade mask to activate only on real horizontal overflow via `ResizeObserver`.
- Replaced WebKit-only `<input switch>` elements with cross-platform accessible switch controls, consistent `:focus-visible` focus rings, and `prefers-reduced-motion` support.
- Upgraded HUD listener errors to offer clickable **Retry** and **Settings** actions directly on the overlay.

### Fixed

- **macOS `CGEventTap` capture**: Added ANSI keycode fallback so `Ctrl+<key>` chords (such as `Ctrl+C`, `Ctrl+D`, `Ctrl+R`) render the physical key rather than empty or control characters while preserving localized Unicode characters; added physical-keycode `ModifierTracker` to prevent false modifier events when releasing one of two symmetric modifiers (e.g. Left Shift while Right Shift remains held); added support for `F16`–`F20`, keypad `Clear`, `Help`, and keypad `Return`.
- **Windows / Linux `rdev` capture**: Prioritized physical key detection for modifiers, navigation/action keys, and `F1`–`F20`, with physical keycode fallbacks when `event.name` is empty or a control character.
- **Keystroke stream recovery**: Handled poisoned mutexes cleanly and cleared listener-started state before emitting stream errors so immediate retries respawn reliably.
- **HUD window geometry**: Clamped HUD sizing and positioning to the active monitor work area and prevented programmatic moves/resizes from overwriting saved user drag coordinates.

### Security

- Enforced a strict Content Security Policy (CSP) in `src-tauri/tauri.conf.json` and replaced the catch-all default capability with least-privilege per-window capabilities (`capabilities/hud.json` and `capabilities/settings.json`).
- Hardened single-file custom theme parsing in both TypeScript and Rust: strict kebab-case ID regex (`^[a-z0-9][a-z0-9-]{0,47}$`) preventing path traversal, 64 KB file size cap, and recursive CSS value sanitization rejecting `;`, `{`, `}`, `url(`, `expression(`, `@import`, `</`, `javascript:`, and ASCII control characters.

### Removed

- Removed legacy `src-tauri/capabilities/default.json` and unreferenced `assets/branding/keytastrophe.jpeg`.
- Cleaned up unused JSX/TSX compiler settings in `tsconfig.json`.

[1.0.0]: https://github.com/livghit/Keytastrophe/releases/tag/v1.0.0
