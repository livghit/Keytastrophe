# Security Policy

## Supported Versions

Security fixes are released on the latest `1.x` minor/patch version:

| Version | Supported |
| --- | --- |
| `1.x` | :white_check_mark: Yes |
| `< 1.0` | :x: No |

## Privacy & Security Model

Keytastrophe observes global keystrokes system-wide so it can display them in real time on your screen. Because global input capture is inherently security-sensitive, Keytastrophe is designed around a strict **local-only, least-privilege** architecture:

- **Listen-only capture**: On macOS, Keytastrophe installs a listen-only `CGEventTap` (`kCGEventTapOptionListenOnly`). It observes key events without intercepting, modifying, or injecting input.
- **Zero network activity**: The app makes no network requests, includes no analytics or telemetry SDKs, and requires no accounts.
- **Zero keystroke persistence**: Keystrokes are streamed strictly over local Tauri IPC to the on-screen HUD and held only in a tiny transient in-memory buffer (3–10 recent items). Keystrokes are never written to disk, logs, or crash dumps.
- **Password & Secure Input protection**:
  - On macOS, Keytastrophe monitors `IsSecureEventInputEnabled()` and surfaces a **Paused — Secure Input** notice whenever macOS enters Secure Event Input (for example, in password fields, Touch ID prompts, or terminal password prompts).
  - You can immediately pause capture and wipe the HUD at any time via the global shortcut (`⌘⌥⇧P` on macOS, `Ctrl+Alt+Shift+P` on Windows/Linux), the menu bar / system tray, or Settings. Pause state is checked lock-free on the listener thread before events reach the frontend.
- **Least-privilege Tauri isolation**:
  - Strict Content Security Policy (`default-src 'self'`, no remote scripts/images/connections) in [`src-tauri/tauri.conf.json`](src-tauri/tauri.conf.json).
  - Scoped per-window capabilities ([`src-tauri/capabilities/hud.json`](src-tauri/capabilities/hud.json) and [`src-tauri/capabilities/settings.json`](src-tauri/capabilities/settings.json)) with no general filesystem or shell plugin exposed to webviews.
  - External URL opening enforces a strict `https://` allowlist in Rust and rejects control characters and whitespace.
- **Custom theme hardening**: Single-file `.json` themes are capped at 64 KB, require a strict kebab-case ID (`^[a-z0-9][a-z0-9-]{0,47}$`) to prevent path traversal, and sanitize all CSS values on both the Rust and TypeScript sides (rejecting `;`, `{`, `}`, `url(`, `expression(`, `@import`, `</`, `javascript:`, and ASCII control characters).
- **Antivirus & Gatekeeper transparency**: Because Keytastrophe registers a global keyboard listener (and initial macOS releases may be ad-hoc signed rather than Apple-notarized), macOS Gatekeeper or security scanners may flag the binary. Every line of source code is open in this repository, and official release downloads publish verifiable `SHA256SUMS.txt` checksums.

## Reporting a Vulnerability

Please **do not** report security or privacy vulnerabilities in public GitHub Issues or Pull Requests.

Instead, report vulnerabilities privately using **GitHub Private Vulnerability Reporting**:

- [Open a private security advisory](https://github.com/livghit/Keytastrophe/security/advisories/new)

### What to Include

- Keytastrophe version (from **Settings → About** or the release tag) and OS version.
- A clear description of the vulnerability and potential impact.
- Minimal reproduction steps, proof-of-concept input (e.g. a malformed theme JSON or IPC payload), or affected file paths.

### Response Expectations

- We aim to acknowledge new reports within **72 hours**.
- Confirmed vulnerabilities will be investigated, fixed on a private branch, and released with coordinated disclosure credit (if desired).
