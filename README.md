<p align="center">
  <img src="assets/branding/keytastrophe-cover.png" alt="Keytastrophe — every key you press, live on screen." width="100%" />
</p>

<p align="center">
  <a href="https://github.com/livghit/Keytastrophe/actions/workflows/ci.yml"><img src="https://github.com/livghit/Keytastrophe/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/livghit/Keytastrophe/releases/latest"><img src="https://img.shields.io/github/v/release/livghit/Keytastrophe?display_name=tag" alt="Latest Release" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/livghit/Keytastrophe" alt="MIT License" /></a>
  <img src="https://img.shields.io/badge/macOS-12.0%2B-000000?logo=apple&logoColor=white" alt="macOS 12.0+" />
  <img src="https://img.shields.io/badge/Tauri-2-FFC131?logo=tauri&logoColor=black" alt="Tauri 2" />
  <a href="https://livghit.github.io/Keytastrophe/"><img src="https://img.shields.io/badge/Live_Showcase-20_Themes-7c9cff" alt="Live Theme Showcase" /></a>
</p>

# Keytastrophe

**Every key you press, live on screen.**

Keytastrophe is a lightweight, free & open-source, themeable desktop app that visualizes your global keystrokes in real time. Built for live demos, stream overlays, screen recordings, shortcut debugging, and anyone who wants to see what their keyboard is actually doing.

Built with [Tauri 2](https://v2.tauri.app/), [Vue 3](https://vuejs.org/), and Rust.

**[Try all 20 built-in themes live in your browser →](https://livghit.github.io/Keytastrophe/)**

<p align="center">
  <img src="assets/screenshots/hud-themes.png" alt="Keytastrophe floating HUD across Liquid Glass, Catppuccin, Tokyo Night, and Dracula themes" width="100%" />
</p>

<p align="center">
  <img src="assets/screenshots/settings-gallery.png" alt="Keytastrophe Settings window and interactive Theme Gallery" width="100%" />
</p>

> [!WARNING]
> **Platform status — please read before downloading**
>
> - ✅ **macOS** — tested and working (Universal Apple Silicon + Intel, macOS 12.0+, native Liquid Glass on macOS 26+).
> - 🟡 **Windows** — implemented, CI-compiled, and unit tested, but **untested on hardware**.
> - 🟡 **Linux** — implemented, CI-compiled, and unit tested, but **untested on hardware**. Uses X11 via `rdev`; Wayland is not supported.
>
> If you try Keytastrophe on Windows or Linux, please submit a [Platform Test Report](https://github.com/livghit/Keytastrophe/issues/new?template=platform_report.yml) with your OS version and what happened. Hardware reports are hugely helpful.

## Download & Install (macOS)

### Option 1: Universal DMG (GitHub Releases)

1. Download **`Keytastrophe_<version>_universal.dmg`** (Apple Silicon + Intel) from [GitHub Releases](https://github.com/livghit/Keytastrophe/releases/latest).
2. Open the `.dmg` and drag **Keytastrophe.app** into **Applications**.
3. Verify the download checksum (optional):
   ```bash
   shasum -a 256 -c SHA256SUMS.txt
   ```

> [!IMPORTANT]
> **Unsigned macOS build — Gatekeeper notice**
>
> Until Apple Developer ID signing and notarization are active, macOS quarantines downloaded releases and may show *"Apple could not verify Keytastrophe"* or *"Keytastrophe is damaged and can't be opened"*.
>
> After copying `Keytastrophe.app` to `/Applications`, clear the quarantine attribute in Terminal:
> ```bash
> xattr -cr /Applications/Keytastrophe.app
> ```
> Or open the app once, then allow it under **System Settings → Privacy & Security → Open Anyway**.
>
> *Updating unsigned builds:* Because ad-hoc builds have a new binary signature on every release, macOS may require removing and re-adding `Keytastrophe.app` under **System Settings → Privacy & Security → Input Monitoring** after an update.

### Option 2: Homebrew Cask (Tap)

Once published to the Homebrew tap (formula maintained in [`packaging/homebrew/keytastrophe.rb`](packaging/homebrew/keytastrophe.rb)):

```bash
brew install --cask livghit/tap/keytastrophe
```

### First-Run macOS Permissions

macOS blocks global keystroke capture until **Input Monitoring** is granted (Keytastrophe uses a listen-only event tap, so **Input Monitoring** is required while **Accessibility** is optional).

1. Launch Keytastrophe and open **Settings → General & Capture → macOS Permissions** (or click **Settings** directly on the HUD banner).
2. Click **Request Permissions** or **Open Settings** to jump straight to **System Settings → Privacy & Security → Input Monitoring** and enable `Keytastrophe.app` (in dev builds, enable `src-tauri/target/debug/keytastrophe` or your Terminal/IDE).
3. Click **Restart Keytastrophe** (or **Retry Capture**) — macOS typically requires a quick relaunch after granting Input Monitoring for the first time.

## Why "Keytastrophe"?

Because watching a rolling feed of every key you press is somewhere between a keyboard visualizer and a small disaster. The name stuck.

## Features (v1.0.0)

- **Floating always-on-top & fullscreen HUD**: Stays visible across macOS Spaces and fullscreen apps (`FullScreenAuxiliary`), starts cleanly in the menu bar without a Dock bounce (`LSUIElement`), and renders with native macOS Liquid Glass (HUD fallback on older macOS, Acrylic on Windows) or custom translucent and solid themed surfaces.
- **Shortcut chord grouping & uppercase letters**: Holding modifiers and tapping keys renders crisp grouped shortcut chords (`⌘⇧K`, `⌘C` `⌘V`) with optional uppercase single-letter keycaps.
- **Configurable global shortcuts**: Toggle **Pause Capture** (`⌘⌥⇧P` / `Ctrl+Alt+Shift+P`) or **Show/Hide HUD** (`⌘⌥⇧H` / `Ctrl+Alt+Shift+H`) from any app, customizable in Settings.
- **20 iconic built-in color schemes**: From native Liquid Glass to Catppuccin, Tokyo Night, Dracula, Nord, Gruvbox, One Dark, Solarized, Rosé Pine, Kanagawa, Monokai, GitHub, and Everforest — theming both the floating HUD and the Settings window. [Preview all 20 live online →](https://livghit.github.io/Keytastrophe/)
- **Follow System light/dark pairing**: Automatically switches between independent Light and Dark theme slots as your OS appearance changes, with one-click pairing for matched families.
- **Single-file custom themes with hot-reload**: Create, customize, import, drag-and-drop, or drop a single `<id>.json` file into the Themes folder to update your HUD live without restarting.
- **Smart repeat collapsing (`×N`)**: Rapid repeated keystrokes (like holding `⌫` or arrows) collapse cleanly into a crisp `×N` badge instead of flooding the bar.
- **Auto-clear inactivity timer**: Automatically fade and clear the HUD after `1.5s`, `3s`, `5s`, or `10s` of inactivity (or keep keys visible until replaced).
- **Flexible layout & placement**: `Compact`, `Medium`, and `Large` HUD sizes, 3–10 visible keycaps, adjustable opacity (`40%–100%`), 6 screen position presets (`top/bottom` × `left/center/right`), and multi-monitor drag position memory.
- **Click-through lock ("Lock HUD")**: Let mouse clicks pass straight through the floating HUD during presentations or streams — with automatic safety unlock whenever an error banner needs interaction.
- **Cross-platform keycap styles**: Switch between `Auto`, `Symbols` (`⌘`, `⇧`, `⌥`, `⌃`, `↩`, `⌫`, `⇥`, `⎋`, arrows), and `Text` labels, with distinct styling for modifiers, actions, function keys (`F1`–`F20`), and characters — plus an option to hide standalone modifiers.
- **macOS Secure Input awareness & sleep/wake recovery**: Surfaces a **Paused — Secure Input** notice automatically when macOS enters Secure Event Input (e.g. password fields) and recovers event-tap capture cleanly across sleep/wake cycles.
- **Built-in macOS permissions helper**: Inspect live Input Monitoring status, jump straight to System Settings, and trigger **Retry Capture** or **Restart Keytastrophe** from Settings.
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

Start by copying [`themes/template.theme.json`](themes/template.theme.json) and renaming it to `<id>.json` (for example `midnight-amber.json`), or create a minimal file like this:

```json
{
  "$schema": "https://raw.githubusercontent.com/livghit/Keytastrophe/master/src/themes/theme.schema.json",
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
3. **Drop into the Themes folder (hot-reload)**: Click **Open Folder** (in **Settings → Themes** or the menu bar / system tray) and save `<id>.json` into `<app_config_dir>/themes/`. Keytastrophe watches the folder and reloads edits live.

> [!NOTE]
> - The filename stem must match `"id"`, which must be kebab-case (`^[a-z0-9][a-z0-9-]{0,47}$`, e.g. `midnight-amber.json`). If starting from `themes/template.theme.json`, rename it to `<id>.json` (not `.theme.json`).
> - Custom themes using the same `id` as a built-in theme cleanly override that built-in theme; deleting the custom file restores the built-in version.
> - Files are capped at 64 KB and sanitized on both the Rust and TypeScript sides (disallowing `;`, `{`, `}`, `url(`, `expression(`, `@import`, `</`, `javascript:`, and ASCII control characters).

### Contribute a built-in theme (zero code edits)

1. Drop a single `<id>.json` file into `src/themes/builtin/` with `"$schema": "../theme.schema.json"`.
2. Run `bun test` and `cargo test --manifest-path src-tauri/Cargo.toml --locked` — built-in themes are auto-discovered at build time in both the frontend (`import.meta.glob`) and Rust (`src-tauri/build.rs`), and validated automatically. Zero TypeScript or Rust edits are required.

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

## Privacy & Responsible Use

Keytastrophe listens to **every keystroke system-wide** while it is running. That is the purpose of the app, so it is built around strict local-only privacy:

- Keystrokes are streamed strictly over local Tauri IPC to the on-screen HUD.
- Keystrokes are **never** written to disk and **never** sent over the network.
- Only a tiny in-memory buffer of the most recent keys (3–10) is kept while visible.
- **macOS Secure Event Input awareness**: When macOS enters Secure Event Input (such as password prompts), Keytastrophe surfaces a **Paused — Secure Input** indicator on the HUD.
- **Pause Capture** (`⌘⌥⇧P` / `Ctrl+Alt+Shift+P` or via the menu bar / system tray) drops keystrokes lock-free on the listener thread before they reach the UI and immediately clears the HUD.
- Only your preferences (`settings.json`), any custom `.json` themes you save in `<app_config_dir>/themes/`, and an optional OS login item (if you enable **Launch at Login**) touch disk.
- Pause capture or quit Keytastrophe before entering passwords or sensitive credentials.

Do not use Keytastrophe to monitor another person's input without their knowledge and consent. Some antivirus tools may flag apps that register global keyboard listeners — the complete source code is open here for inspection. See [`SECURITY.md`](SECURITY.md) for the full security model and private vulnerability reporting.

## Development, Testing & Release Builds

### Requirements

- **macOS 12.0+** (tested), or Windows / Linux X11 (untested)
- [Rust](https://www.rust-lang.org/tools/install) (stable, `1.90+`, edition `2024`)
- [Bun](https://bun.sh/) (`1.x` — required by workspace scripts and `src-tauri/tauri.conf.json` build hooks)
- [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/) for your platform
  - macOS: Xcode Command Line Tools
  - Windows: Microsoft C++ Build Tools + WebView2
  - Linux: WebKitGTK (`libwebkit2gtk-4.1-dev`), GTK 3, `libayatana-appindicator3-dev`, `libx11-dev`, `libxtst-dev`, `libxi-dev`

### Run in development

```bash
git clone https://github.com/livghit/Keytastrophe.git
cd Keytastrophe
bun install
bun tauri dev
```

### Run tests & checks

```bash
# Frontend unit tests (theme schema, sanitization, built-in themes, keycaps, composables)
bun test

# Vue / TypeScript typecheck
bun run check

# Frontend production bundle & online showcase website build
bun run build
bunx vite build --config website/vite.config.ts

# Rust formatting, lints, and unit tests
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --locked
```

### Build a release bundle

```bash
# Native architecture bundle
bun tauri build

# macOS Universal binary (Apple Silicon + Intel)
rustup target add aarch64-apple-darwin x86_64-apple-darwin
bun tauri build --target universal-apple-darwin --bundles app,dmg
```

Optimized release bundles (compiled with LTO and symbol stripping) are written to `src-tauri/target/<target>/release/bundle/`.

## How It Works

1. The Vue HUD creates a Tauri [`Channel`](https://v2.tauri.app/develop/calling-frontend/#channels) and calls `start_keystroke_stream`.
2. Rust spawns a dedicated OS listener thread (`CGEventTap` on macOS, `rdev` on Windows/Linux) and streams canonical key names + held modifier chords over the channel while honoring lock-free pause checks and macOS Secure Event Input state.
3. Settings and custom themes live in Rust (`settings.json` and `<app_config_dir>/themes/*.json`). Changes broadcast `settings-changed` and `themes-changed` events to all windows and keep the tray menu and global shortcuts in sync.
4. Both windows resolve the active theme into 59 `--st-*` CSS custom properties and coordinate native glass vs painted surface modes via `set_hud_surface_mode`.

### Code map

| Path | What lives there |
| --- | --- |
| `src/HudWindow.vue` | Floating HUD: themed keycaps, chord grouping, repeat badges, Secure Input notice, drag, click-through, error recovery |
| `src/SettingsWindow.vue` | Resizable 4-tab Settings window (`Themes`, `HUD`, `General & Capture`, `About`) |
| `src/components/` | `ThemeGallery`, `ThemePreview`, `ThemeEditorModal`, and reusable UI primitives |
| `src/themes/` | Single-file schema (`schema.ts`, `theme.schema.json`), `registry.ts`, `applyTheme.ts`, and `builtin/*.json` |
| `src/composables/` | `useSettings.ts`, `useTheme.ts`, and `useKeystrokeStream.ts` |
| `src/keycaps.ts` | Cross-platform keycap formatting (`auto` / `symbols` / `text`), chords, and categories |
| `themes/template.theme.json` | Copy-and-edit starter template for custom themes (rename to `<id>.json` when installing) |
| `src-tauri/src/lib.rs` | Tauri builder, startup placement, global shortcuts, reopen/drag handlers, IPC wiring |
| `src-tauri/src/settings.rs` | Versioned `settings.json` persistence, serialized atomic saves, validation, migration |
| `src-tauri/src/themes.rs` | Custom theme storage, CSS sanitization, live folder watcher, and commands |
| `src-tauri/src/windows.rs` | HUD size/position math, fullscreen & multi-monitor clamping, click-through, native glass effects |
| `src-tauri/src/tray.rs` | Menu bar / system tray menu, permission status, and live tooltips |
| `src-tauri/src/keystroke.rs` | Channel stream lifecycle, Secure Input state, and error recovery |
| `src-tauri/src/permissions.rs` | macOS Input Monitoring / Accessibility checks, Wayland detection, System Settings helpers |
| `src-tauri/src/listener/` | Native macOS `CGEventTap` (`macos.rs`) and Windows/Linux `rdev` (`rdev_backend.rs`) |
| `src-tauri/capabilities/` | Least-privilege per-window Tauri capabilities (`hud.json`, `settings.json`) |
| `src-tauri/Info.plist` | macOS `LSUIElement` configuration for clean Dockless menu-bar launch |
| `website/` | Static interactive 20-theme web showcase deployed to GitHub Pages |
| `.github/workflows/` | Cross-platform CI (`ci.yml`), macOS Universal release automation (`release.yml`), and Pages (`pages.yml`) |
| `packaging/homebrew/` | Homebrew Cask formula (`keytastrophe.rb`) for macOS tap distribution |

### Why not `rdev` on macOS?

`rdev` resolves typed characters via Carbon TIS APIs. On macOS 26+, `TSMGetInputSourceProperty` asserts that it runs on the main queue — calling it from the event-tap thread crashes the process with `SIGTRAP` on the first keystroke. Keytastrophe uses a native listen-only `CGEventTap` with `CGEventKeyboardGetUnicodeString` and an ANSI keycode fallback for `Ctrl` chords on macOS, avoiding TIS/TSM calls entirely.

## Testing Status

| Platform | Status | Notes |
| --- | --- | --- |
| macOS | ✅ Tested | Native `CGEventTap` backend; Universal Apple Silicon + Intel; requires Input Monitoring |
| Windows | 🟡 Untested on hardware | `rdev` backend + unit-tested key mapping included; CI-compiled |
| Linux | 🟡 Untested on hardware | `rdev` backend + unit-tested key mapping included; CI-compiled; X11 only (no Wayland) |

## Roadmap

- [x] Theme system with 20 built-in schemes and single-file custom themes with hot-reload.
- [x] Shortcut chord grouping, global shortcuts, fullscreen HUD, Secure Input notice, repeat collapsing, auto-hide timer, and click-through lock.
- [x] Built-in macOS permissions helper, relaunch/retry recovery, and Dockless `LSUIElement` startup.
- [x] Cross-platform CI workflows, macOS Universal release automation, and interactive online theme showcase.
- [ ] Verify end-to-end on Windows hardware and ship Windows installers.
- [ ] Verify end-to-end on Linux X11, ship Linux packages, and explore Wayland support.
- [ ] Add Apple Developer signed and notarized macOS release builds.

## Contributing

Issues, platform test reports, theme contributions, and pull requests are welcome! Read [`CONTRIBUTING.md`](CONTRIBUTING.md) and our [`CODE_OF_CONDUCT.md`](CODE_OF_CONDUCT.md) to get started.

- **Adding a theme?** Drop `<id>.json` into `src/themes/builtin/` and run `bun test` + `cargo test --manifest-path src-tauri/Cargo.toml --locked`.
- **Testing on Windows or Linux?** Submit a [Platform Test Report](https://github.com/livghit/Keytastrophe/issues/new?template=platform_report.yml).
- **Reporting a security issue?** See [`SECURITY.md`](SECURITY.md).
- **Release history?** See [`CHANGELOG.md`](CHANGELOG.md).

## License

MIT. See [`LICENSE`](LICENSE).

---

**TL;DR:** it shows every key you press, styled in 20+ one-file themes. macOS works today; Windows and Linux are next. Press `⌘⌥⇧P` (or quit) before typing your password.
