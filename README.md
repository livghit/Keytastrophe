<p align="center">
  <img src="assets/branding/keytastrophe-cover.png" alt="Keytastrophe — every key you press, live on screen." width="100%" />
</p>

# Keytastrophe

**Every key you press, live on screen.**

Keytastrophe is a lightweight, themeable desktop app that visualizes your global keystrokes in real time. Built for live demos, stream overlays, screen recordings, shortcut debugging, and anyone who wants to see what their keyboard is actually doing.

Built with [Tauri 2](https://v2.tauri.app/), [Vue 3](https://vuejs.org/), and Rust.

> [!WARNING]
> **Platform status — please read before downloading**
>
> - ✅ **macOS** — tested and working (macOS 12.0+, native Liquid Glass on macOS 26+).
> - 🟡 **Windows** — implemented and key-mapping unit tested, but **untested on hardware**.
> - 🟡 **Linux** — implemented and key-mapping unit tested, but **untested on hardware**. Uses X11 via `rdev`; Wayland is not supported.
>
> If you try Keytastrophe on Windows or Linux, please [open an issue](https://github.com/livghit/Keytastrophe/issues) with your OS version and what happened. Test reports from those platforms are hugely helpful.

## Why "Keytastrophe"?

Because watching a rolling feed of every key you press is somewhere between a keyboard visualizer and a small disaster. The name stuck.

## Features (v1.0.0)

- **Floating always-on-top HUD**: Native macOS Liquid Glass material (HUD fallback on older macOS, Acrylic on Windows) plus custom translucent and solid themed surfaces across all platforms.
- **20 iconic built-in color schemes**: From native Liquid Glass to Catppuccin, Tokyo Night, Dracula, Nord, Gruvbox, One Dark, Solarized, Rosé Pine, Kanagawa, Monokai, GitHub, and Everforest — theming both the floating HUD and the Settings window.
- **Follow System light/dark pairing**: Automatically switches between independent Light and Dark theme slots as your OS appearance changes, with one-click pairing for matched families.
- **Single-file custom themes with hot-reload**: Create, customize, import, drag-and-drop, or drop a single `.json` file into the Themes folder to update your HUD live without restarting.
- **Smart repeat collapsing (`×N`)**: Rapid repeated keystrokes (like holding `⌫` or arrows) collapse cleanly into a crisp `×N` badge instead of flooding the bar.
- **Auto-clear inactivity timer**: Automatically fade and clear the HUD after `1.5s`, `3s`, `5s`, or `10s` of inactivity (or keep keys visible until replaced).
- **Flexible layout & placement**: `Compact`, `Medium`, and `Large` HUD sizes, 3–10 visible keycaps, adjustable opacity (`40%–100%`), 6 screen position presets (`top/bottom` × `left/center/right`), and multi-monitor drag position memory.
- **Click-through lock ("Lock HUD")**: Let mouse clicks pass straight through the floating HUD during presentations or streams, toggleable from Settings or the menu bar / system tray.
- **Cross-platform keycap styles**: Switch between `Auto`, `Symbols` (`⌘`, `⇧`, `⌥`, `⌃`, `↩`, `⌫`, `⇥`, `⎋`, arrows), and `Text` labels, with distinct styling for modifiers, actions, function keys (`F1`–`F20`), and characters — plus an option to hide modifiers.
- **Built-in macOS permissions helper**: Check Input Monitoring and Accessibility status, request access, and jump straight to the right System Settings pane from **Settings → General & Capture**.
- **Menu bar / system tray first**: Runs quietly with no Dock icon. Show/hide the HUD, pause/resume capture, lock click-through, reset position, open Settings, open the Themes folder, or quit.
- **100% local privacy**: No accounts, no analytics, no network calls, strict Tauri CSP, and least-privilege per-window capabilities.

## Built-in Themes

Keytastrophe ships with 20 single-file themes in [`src/themes/builtin/`](src/themes/builtin/). `glass-dark` and `glass-light` use `native-glass` surface mode; all other built-in themes default to `translucent`.

| Name | ID | Appearance | Paired Theme |
| --- | --- | --- | --- |
| Liquid Glass Dark | `glass-dark` | Dark | `glass-light` |
| Liquid Glass Light | `glass-light` | Light | `glass-dark` |
| Catppuccin Latte | `catppuccin-latte` | Light | `catppuccin-mocha` |
| Catppuccin Mocha | `catppuccin-mocha` | Dark | `catppuccin-latte` |
| Dracula | `dracula` | Dark | — |
| Everforest Dark | `everforest-dark` | Dark | — |
| GitHub Dark | `github-dark` | Dark | `github-light` |
| GitHub Light | `github-light` | Light | `github-dark` |
| Gruvbox Dark | `gruvbox-dark` | Dark | `gruvbox-light` |
| Gruvbox Light | `gruvbox-light` | Light | `gruvbox-dark` |
| Kanagawa | `kanagawa` | Dark | — |
| Monokai | `monokai` | Dark | — |
| Nord | `nord` | Dark | — |
| One Dark | `one-dark` | Dark | — |
| Rosé Pine | `rose-pine` | Dark | `rose-pine-dawn` |
| Rosé Pine Dawn | `rose-pine-dawn` | Light | `rose-pine` |
| Solarized Dark | `solarized-dark` | Dark | `solarized-light` |
| Solarized Light | `solarized-light` | Light | `solarized-dark` |
| Tokyo Night | `tokyo-night` | Dark | `tokyo-night-day` |
| Tokyo Night Day | `tokyo-night-day` | Light | `tokyo-night` |

## Create a Theme in One File

Every Keytastrophe theme — built-in or user-created — is a **single JSON file** (`schemaVersion: 1`). You only need to define 8 core `palette` colors; all 59 HUD, keycap, typography, and Settings UI tokens derive automatically with WCAG-aware contrast.

Start by copying [`themes/template.theme.json`](themes/template.theme.json), or create a minimal file like this:

```json
{
  "$schema": "https://raw.githubusercontent.com/livghit/Keytastrophe/main/src/themes/theme.schema.json",
  "schemaVersion": 1,
  "id": "midnight-amber",
  "name": "Midnight Amber",
  "appearance": "dark",
  "palette": {
    "bg": "#151311",
    "surface": "#25201b",
    "fg": "#f6efe4",
    "fgMuted": "#a89b89",
    "accent": "#f59e0b",
    "accentSecondary": "#38bdf8",
    "border": "rgba(246, 239, 228, 0.14)",
    "danger": "#f87171"
  }
}
```

Pointing `"$schema"` at [`src/themes/theme.schema.json`](src/themes/theme.schema.json) (or the raw GitHub URL above) gives you instant autocomplete and inline validation in VS Code and other JSON Schema–aware editors.

### Install & live-reload a custom theme

Open **Settings → Themes** and choose whichever workflow fits best:

1. **Create visually or in JSON**: Click **New Theme** (or **Duplicate** any existing theme) to edit colors in the Visual tab or raw JSON in the JSON tab with a live mini-HUD preview, then click **Save & Apply**.
2. **Import or drag-and-drop**: Click **Import `.json`** or drag a `.json` file directly onto the Themes tab.
3. **Drop into the Themes folder (hot-reload)**: Click **Open Folder** (in **Settings → Themes** or the menu bar / system tray) and save `<id>.json` into `<app_config_dir>/themes/`. Keytastrophe watches the folder and reloads edits live within a second.

> [!NOTE]
> - The filename stem must match `"id"`, which must be kebab-case (`^[a-z0-9][a-z0-9-]{0,47}$`, e.g. `midnight-amber.json`).
> - Custom themes using the same `id` as a built-in theme cleanly override that built-in theme; deleting the custom file restores the built-in version.
> - Files are capped at 64 KB and sanitized on both the Rust and TypeScript sides (disallowing `;`, `{`, `}`, `url(`, `expression(`, `@import`, `</`, `javascript:`, and ASCII control characters).

### Contribute a built-in theme (zero code edits)

1. Drop a single `<id>.json` file into `src/themes/builtin/` with `"$schema": "../theme.schema.json"`.
2. Run `bun test` — built-in themes are auto-discovered at build time via `import.meta.glob` and automatically validated by the test suite. Zero TypeScript or Rust edits are required.

### Optional override blocks & `hud.surfaceMode`

Any theme can override derived tokens with four optional top-level sections (see [`src/themes/theme.schema.json`](src/themes/theme.schema.json) for the full list):

- **`hud`** — HUD container surface (`surfaceMode`, `bg`, `bgFallback`, `border`, `highlight`, `shadow`, `blur`, `radius`, `messageFg`, `controlBg/Fg/Border`, `dangerBg/Fg`, `ageFadeStep`, `ageMinOpacity`).
- **`keycap`** — Base keycap (`bg`, `fg`, `border`, `highlight`, `shadow`, `radius`), `modifier` and `action` variants, `latest` (`border`, `glow`), and `badge` (`bg`, `fg`, `border` for `×N` repeat counts).
- **`typography`** — `fontFamily`, `keycapWeight` (`100`–`900`), and `wordLetterSpacing`.
- **`ui`** — Settings window chrome (`windowBg`, `surface`, `surfaceHover`, `border`, `separator`, `fg`, `fgMuted`, `accent`, `accentFg`, `control*`, `switchOffBg`, `switchThumb`, `danger*`, `success`, `warning`, `focusRing`).

`hud.surfaceMode` controls how the floating HUD window renders:

| Value | Behavior |
| --- | --- |
| `"native-glass"` | Native OS glass material (macOS Liquid Glass / HUD window effect, Windows Acrylic), falling back to `hud.bgFallback` where unsupported. |
| `"translucent"` *(default)* | Painted semi-transparent surface (`hud.bg`) with CSS backdrop blur (`hud.blur`) across all platforms. |
| `"solid"` | Opaque painted surface (`hud.bg`) with zero backdrop blur for crisp legibility over busy backgrounds. |

## Privacy and Responsible Use

Keytastrophe listens to **every keystroke system-wide** while it is running. That is the purpose of the app, so it is built around strict local-only privacy:

- Keystrokes are streamed strictly over local Tauri IPC to the on-screen HUD.
- Keystrokes are **never** written to disk and **never** sent over the network.
- Only a tiny in-memory buffer of the most recent keys (3–10) is kept while visible.
- **Pause Capture** drops keystrokes lock-free on the listener thread before they reach the UI and clears the HUD.
- Only your preferences (`settings.json`), any custom `.json` themes you save in `<app_config_dir>/themes/`, and an optional OS login item (if you enable **Launch at login**) touch disk.
- Pause capture or quit Keytastrophe before entering passwords or sensitive credentials.

Do not use Keytastrophe to monitor another person's input without their knowledge and consent. Some antivirus tools may flag apps that register global keyboard listeners — the complete source code is open here for inspection.

## Requirements

- **macOS 12.0+** (tested), or Windows / Linux X11 (untested)
- [Rust](https://www.rust-lang.org/tools/install) (stable, `1.88+`)
- [Bun](https://bun.sh/) (recommended) or npm
- [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/) for your platform
  - macOS: Xcode Command Line Tools
  - Windows: Microsoft C++ Build Tools + WebView2
  - Linux: WebKitGTK and standard Tauri system libraries

## Development, Testing & Release Builds

### Run in development

```bash
git clone https://github.com/livghit/Keytastrophe.git
cd Keytastrophe
bun install
bun tauri dev
```

With npm instead of Bun:

```bash
npm install
npx tauri dev
```

### Run tests & checks

```bash
# Frontend unit tests (theme schema, sanitization, all 20 built-in themes, keycaps)
bun test

# Vue / TypeScript typecheck
bun run check

# Frontend production bundle check
bun run build

# Rust unit tests, lints, and formatting
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
```

### Build a release bundle

```bash
bun tauri build
```

Optimized release bundles (compiled with LTO and symbol stripping) are written to `src-tauri/target/release/bundle/`.

### macOS permissions

macOS blocks global keystroke capture until you grant access. If the HUD opens without showing keystrokes — or displays a permission error — open **Settings → General & Capture → macOS Permissions** to inspect live status, prompt for access, and jump straight to the right pane, or grant them manually:

1. Open **System Settings → Privacy & Security**.
2. Enable Keytastrophe under **Input Monitoring** and **Accessibility**.
   - Dev builds: enable `src-tauri/target/debug/keytastrophe` (or the Terminal/IDE that launched it).
   - Release builds: enable `Keytastrophe.app`.
3. Quit and restart Keytastrophe (or click **Retry** directly on the HUD error bar).

## How It Works

1. The Vue HUD creates a Tauri [`Channel`](https://v2.tauri.app/develop/calling-frontend/#channels) and calls `start_keystroke_stream`.
2. Rust spawns a dedicated OS listener thread (`CGEventTap` on macOS, `rdev` on Windows/Linux) and streams canonical key names over the channel while honoring lock-free pause checks.
3. Settings and custom themes live in Rust (`settings.json` and `<app_config_dir>/themes/*.json`). Changes broadcast `settings-changed` and `themes-changed` events to all windows and keep the tray menu in sync.
4. Both windows resolve the active theme into 59 `--st-*` CSS custom properties and coordinate native glass vs painted surface modes via `set_hud_surface_mode`.

### Code map

| Path | What lives there |
| --- | --- |
| `src/HudWindow.vue` | Floating HUD: themed keycaps, repeat badges, drag, click-through, error recovery |
| `src/SettingsWindow.vue` | Resizable 4-tab Settings window (`Themes`, `HUD`, `General & Capture`, `About`) |
| `src/components/` | `ThemeGallery`, `ThemePreview`, `ThemeEditorModal`, and reusable UI primitives |
| `src/themes/` | Single-file schema (`schema.ts`, `theme.schema.json`), `registry.ts`, `applyTheme.ts`, and `builtin/*.json` |
| `src/composables/` | `useSettings.ts`, `useTheme.ts`, and `useKeystrokeStream.ts` |
| `src/keycaps.ts` | Cross-platform keycap formatting (`auto` / `symbols` / `text`) and categories |
| `themes/template.theme.json` | Copy-and-edit starter template for custom themes |
| `src-tauri/src/lib.rs` | Tauri builder, startup window placement, drag persistence, IPC wiring |
| `src-tauri/src/settings.rs` | Versioned `settings.json` persistence, validation, migration, and commands |
| `src-tauri/src/themes.rs` | Custom theme storage, CSS sanitization, live folder watcher, and commands |
| `src-tauri/src/windows.rs` | HUD size/position math, work-area clamping, click-through, native glass effects |
| `src-tauri/src/tray.rs` | Menu bar / system tray menu and live status tooltips |
| `src-tauri/src/keystroke.rs` | Channel stream lifecycle and error recovery |
| `src-tauri/src/permissions.rs` | macOS Input Monitoring & Accessibility checks and System Settings helpers |
| `src-tauri/src/listener/` | Native macOS `CGEventTap` (`macos.rs`) and Windows/Linux `rdev` (`rdev_backend.rs`) |
| `src-tauri/capabilities/` | Least-privilege per-window Tauri capabilities (`hud.json`, `settings.json`) |

### Why not `rdev` on macOS?

`rdev` resolves typed characters via Carbon TIS APIs. On macOS 26+, `TSMGetInputSourceProperty` asserts that it runs on the main queue — calling it from the event-tap thread crashes the process with `SIGTRAP` on the first keystroke. Keytastrophe uses a native listen-only `CGEventTap` with `CGEventKeyboardGetUnicodeString` and an ANSI keycode fallback for `Ctrl` chords on macOS, avoiding TIS/TSM calls entirely.

## Testing Status

| Platform | Status | Notes |
| --- | --- | --- |
| macOS | ✅ Tested | Native `CGEventTap` backend; requires Input Monitoring and Accessibility |
| Windows | 🟡 Untested on hardware | `rdev` backend + unit-tested key mapping included |
| Linux | 🟡 Untested on hardware | `rdev` backend + unit-tested key mapping included; X11 only (no Wayland) |

## Roadmap

- [x] Theme system with 20 built-in schemes and single-file custom themes with hot-reload.
- [x] Pause/resume capture, repeat collapsing, auto-hide timer, and click-through lock.
- [x] Built-in macOS permissions status & helper UI.
- [ ] Verify end-to-end on Windows hardware.
- [ ] Verify end-to-end on Linux X11 and explore Wayland support.
- [ ] Add signed and notarized macOS release builds.
- [ ] Add cross-platform CI workflows.

## Contributing

Issues, platform test reports, theme contributions, and pull requests are welcome!

- **Adding a theme?** Drop a single `<id>.json` into `src/themes/builtin/` and run `bun test`.
- **Testing on Windows or Linux?** Open an issue with your OS version, build result, whether keys appeared, and any terminal output.
- **Touching macOS capture?** Keep `src-tauri/src/listener/macos.rs` free of off-main-thread Carbon TIS/TSM calls (`TISCopyCurrentKeyboardInputSource`, `TSMGetInputSourceProperty`, `UCKeyTranslate`).

See [CHANGELOG.md](CHANGELOG.md) for release history.

## License

MIT. See [LICENSE](LICENSE).

---

**TL;DR:** it shows every key you press, styled in 20+ one-file themes. macOS works today; Windows and Linux are next. Pause or quit before typing your password.
