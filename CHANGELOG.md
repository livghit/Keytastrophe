# Changelog

All notable changes to **Keytastrophe** are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [1.0.0] - 2027-01-01

### Added

- **Single-file theme engine & 20 built-in color schemes**: Schema-validated single-file JSON themes (`schemaVersion: 1`, [`src/themes/theme.schema.json`](src/themes/theme.schema.json)), auto-discovered at build time in both the frontend (`import.meta.glob`) and Rust (`src-tauri/build.rs`) from `src/themes/builtin/*.json`. Every HUD, keycap, typography, and UI token derives automatically from an 8-color `palette` + `appearance`, with optional `hud`, `keycap`, `typography`, and `ui` overrides.
  - Built-in themes: *Liquid Glass Dark/Light*, *Catppuccin Mocha/Latte*, *Tokyo Night/Day*, *GitHub Dark/Light*, *Gruvbox Dark/Light*, *Rosé Pine/Dawn*, *Solarized Dark/Light*, *Dracula*, *Nord*, *One Dark*, *Kanagawa*, *Monokai*, and *Everforest Dark*.
- **Custom themes with live hot-reload**: Drop any `<id>.json` file into `<app_config_dir>/themes/` (monitored automatically, emitting `themes-changed`), import or drag-and-drop `.json` files in Settings, or build themes in the integrated Visual + JSON Theme Editor with a live mini-HUD preview and starter template [`themes/template.theme.json`](themes/template.theme.json).
- **Follow System Appearance**: Automatic OS light/dark theme switching with independent Light and Dark theme slots, one-click pairing for matched families, and clear feedback when assigning an inactive slot.
- **Shortcut chord grouping & uppercase letters**: Group held modifiers with their target key into crisp chords (`⌘⇧K`, `⌘C` `⌘V`) with a configurable toggle for uppercase single-letter keycaps.
- **Configurable global shortcuts**: Pause/Resume Capture (`⌘⌥⇧P` / `Ctrl+Alt+Shift+P`) and Show/Hide HUD (`⌘⌥⇧H` / `Ctrl+Alt+Shift+H`) from any application, configurable in Settings with live registration status.
- **Floating HUD customization & native macOS polish**:
  - Three HUD surface modes (`native-glass`, `translucent`, `solid`), three HUD sizes (`Compact`, `Medium`, `Large`), 3–10 visible keycaps, adjustable opacity (`40%–100%`), 6 screen anchor presets, multi-monitor drag position persistence, and **Lock HUD (Click-Through)** mode.
  - Fullscreen & Spaces visibility on macOS (`FullScreenAuxiliary`), clean Dockless startup (`LSUIElement` via `src-tauri/Info.plist`), macOS HIG squircle app icons, and sleep/wake event-tap recovery.
  - **macOS Secure Event Input awareness**: Automatically surfaces a **Paused — Secure Input** notice when macOS enters Secure Event Input (e.g. password fields).
  - Smart repeat collapsing (`×N` badge), auto-clear inactivity timer (`Never`, `1.5s`, `3s`, `5s`, `10s`), toggleable standalone modifiers, and cross-platform keycap label styles (`Auto`, `Symbols`, `Text`).
- **Settings window overhaul**: Resizable, fully themed 4-tab Settings window (**Themes**, **HUD**, **General & Capture**, **About**) featuring an interactive 10-key live mini-HUD preview, accessible controls, dynamic app version, GitHub/license/theme credit links, and two-step Reset All Settings confirmation.
- **macOS permissions & recovery workflow**: Input Monitoring status and Accessibility checks, native prompts, deep-linked System Settings shortcuts, and in-app **Retry Capture** and **Restart Keytastrophe** recovery actions, plus Linux Wayland session detection.
- **Menu bar / system tray enhancements**: **Lock HUD (Click-Through)** toggle, **Open Themes Folder** shortcut, permission status awareness, macOS `Reopen` handling, and dynamic status tooltips (`Paused`, `Locked`).
- **Open-source CI/CD, web showcase & packaging**:
  - Cross-platform GitHub Actions CI ([`.github/workflows/ci.yml`](.github/workflows/ci.yml)) running frontend checks/tests/builds, showcase website builds, and Rust `fmt`/`clippy`/`test` across macOS, Linux, and Windows.
  - Tagged macOS Universal release workflow ([`.github/workflows/release.yml`](.github/workflows/release.yml)) producing `.dmg`, `.app.tar.gz`, `SHA256SUMS.txt`, optional Apple Developer signing/notarization, and draft GitHub Releases.
  - Interactive 20-theme static web showcase (`website/`) deployed to GitHub Pages ([`.github/workflows/pages.yml`](.github/workflows/pages.yml)).
  - Homebrew Cask formula template ([`packaging/homebrew/keytastrophe.rb`](packaging/homebrew/keytastrophe.rb)) and full community health files ([`CONTRIBUTING.md`](CONTRIBUTING.md), [`SECURITY.md`](SECURITY.md), [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md), issue/PR templates, Dependabot).

### Changed

- Upgraded persisted configuration (`settings.json`) to `schemaVersion: 1` (camelCase JSON) with strict validation/clamping, serialized atomic temp-file-and-rename saves, and automatic migration from legacy `{ "key_count": N }` files.
- Switched pause checks on the keystroke listener thread to a lock-free `AtomicBool`.
- Improved WCAG AA contrast across light and glass built-in themes, added a minimum opacity floor for aged keycaps, and switched leading-edge fade masking to activate only on real horizontal overflow.
- Replaced WebKit-only `<input switch>` elements with cross-platform accessible switch controls, consistent `:focus-visible` rings, coalesced settings IPC updates, and `prefers-reduced-motion` support.
- Updated built-in theme validation so adding a new `<id>.json` file in `src/themes/builtin/` works with zero TypeScript or Rust edits.

### Fixed

- **macOS HUD chrome & theme switching**: Eliminated rectangular window frame and shadow artifacts when switching between `native-glass` and painted (`translucent`/`solid`) themes on macOS (`cd4a962`), and prevented startup glass flash for non-glass themes.
- **Click-through error lockout**: Automatically bypasses HUD click-through whenever a capture error banner is active so **Retry** and **Settings** actions remain clickable.
- **macOS `CGEventTap` capture & permissions**: Added ANSI keycode fallback for `Ctrl+<key>` chords, physical-keycode `ModifierTracker` for symmetric modifiers, `F16`–`F20` / keypad `Clear` / `Help` / `Return` support, proper Accessibility prompt support, and accurate Input Monitoring requirement messaging.
- **Windows / Linux `rdev` capture**: Prioritized physical key detection, added held-modifier `KeyRelease` tracking to eliminate auto-repeat floods, improved mixed-DPI Windows HUD placement, and replaced raw debug error formatting with readable messages.
- **Keystroke stream & window geometry**: Handled poisoned mutexes cleanly, protected anchor presets from OS display-change moves, clamped HUD bounds to active monitor work areas, and reaped spawned OS child processes.

### Security

- Enforced a strict Content Security Policy (CSP) in [`src-tauri/tauri.conf.json`](src-tauri/tauri.conf.json), least-privilege per-window capabilities (`capabilities/hud.json`, `capabilities/settings.json`), and a strict `https://` allowlist for opening external links.
- Hardened single-file custom theme parsing in both TypeScript and Rust: strict kebab-case ID regex (`^[a-z0-9][a-z0-9-]{0,47}$`) preventing path traversal, 64 KB file size cap, and recursive CSS value sanitization rejecting `;`, `{`, `}`, `url(`, `expression(`, `@import`, `</`, `javascript:`, and ASCII control characters.

### Removed

- Removed legacy `src-tauri/capabilities/default.json` and unreferenced `assets/branding/keytastrophe.jpeg`.
- Cleaned up unused JSX/TSX compiler settings in `tsconfig.json`.

[1.0.0]: https://github.com/livghit/Keytastrophe/releases/tag/v1.0.0
