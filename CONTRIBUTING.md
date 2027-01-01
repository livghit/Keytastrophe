# Contributing to Keytastrophe

Thank you for considering contributing to **Keytastrophe**! Bug reports, macOS/Windows/Linux hardware test reports, single-file themes, documentation improvements, and code pull requests are all welcome.

By participating in this project, you agree to abide by our [Code of Conduct](CODE_OF_CONDUCT.md).

## Ways to Contribute

- **Add a built-in color theme** — drop a single JSON file into `src/themes/builtin/` with zero TypeScript or Rust edits.
- **Test on Windows or Linux (X11)** — open a [Platform Test Report](https://github.com/livghit/Keytastrophe/issues/new?template=platform_report.yml) with your OS, display setup, and results.
- **Report bugs or suggest improvements** — open a [Bug Report](https://github.com/livghit/Keytastrophe/issues/new?template=bug_report.yml).
- **Submit code or docs PRs** — fix issues, improve native platform support, or polish the UI and web showcase.

## Prerequisites

- **[Bun](https://bun.sh/)** (`1.x`) — required (used for workspace scripts, unit tests, and Tauri build hooks in `src-tauri/tauri.conf.json`)
- **[Rust](https://www.rust-lang.org/tools/install)** (stable `1.90+`, Rust Edition `2024`)
- **[Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/)**:
  - **macOS**: Xcode Command Line Tools (`xcode-select --install`)
  - **Windows**: Microsoft C++ Build Tools + WebView2
  - **Linux**: `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, `libx11-dev`, `libxtst-dev`, `libxi-dev`, `libxdo-dev`, `libssl-dev`, `patchelf`

## Local Development

```bash
git clone https://github.com/livghit/Keytastrophe.git
cd Keytastrophe
bun install
bun tauri dev
```

### macOS Development Permissions

macOS blocks global keystroke capture until **Input Monitoring** is granted. During development, enable the dev binary (`src-tauri/target/debug/keytastrophe`) or the Terminal/IDE launching `bun tauri dev` under **System Settings → Privacy & Security → Input Monitoring**, then restart the app.

## Verification Checklist

Run all checks locally before opening a pull request (the same commands run in [`.github/workflows/ci.yml`](.github/workflows/ci.yml)):

```bash
# Frontend typecheck, tests, and production bundle
bun run check
bun test
bun run build

# Showcase website build
bunx vite build --config website/vite.config.ts

# Rust formatting, lints, and unit tests
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --locked
```

## Contributing a Built-in Theme (Zero Code Edits)

Every built-in theme is a single schema-validated JSON file auto-discovered at build time by both the frontend (`import.meta.glob`) and the Rust backend (`src-tauri/build.rs`). **No TypeScript or Rust changes are required.**

1. Copy [`themes/template.theme.json`](themes/template.theme.json) to `src/themes/builtin/<id>.json`.
   - **Important**: Rename the file to `<id>.json` (not `.theme.json`). The filename stem must match `"id"`, which must be kebab-case (`^[a-z0-9][a-z0-9-]{0,47}$`).
2. Update `"$schema"` to `"../theme.schema.json"` so editors validate against [`src/themes/theme.schema.json`](src/themes/theme.schema.json).
3. Fill in `"id"`, `"name"`, `"author"` (crediting the upstream palette author), `"description"`, `"appearance"` (`"dark"` or `"light"`), and the 8 core `"palette"` colors.
   - If submitting a light/dark pair, set `"family"` and `"pairId"` on both files.
   - Ensure text and muted UI colors meet **WCAG AA contrast (>= 4.5:1)** against their backgrounds.
   - Keep the file under 64 KB and use only safe CSS values (no `;`, `{`, `}`, `url(`, `expression(`, `@import`, `</`, or `javascript:`).
4. Validate your theme:
   ```bash
   bun test
   cargo test --manifest-path src-tauri/Cargo.toml --locked
   ```
5. Preview it in the app (`bun tauri dev`) or the web showcase (`bunx vite --config website/vite.config.ts`) and include a screenshot in your PR.

## Platform & Architecture Guidelines

- **macOS event tap thread safety (`src-tauri/src/listener/macos.rs`)**: Never invoke Carbon TIS/TSM APIs (`TISCopyCurrentKeyboardInputSource`, `TSMGetInputSourceProperty`, `UCKeyTranslate`) off the main thread. On macOS 26+, `TSMGetInputSourceProperty` asserts main-queue execution and terminates the app with `SIGTRAP`.
- **Security & privacy boundaries**:
  - Keep `src-tauri/capabilities/hud.json` and `src-tauri/capabilities/settings.json` strictly least-privilege.
  - Preserve the strict CSP in `src-tauri/tauri.conf.json` and never introduce network calls or keystroke disk logging.
- **Formatting**: Respect [`.editorconfig`](.editorconfig) (2-space indentation for TS/Vue/JSON/YAML, 4-space indentation for Rust, LF line endings).

## Pull Request Process

1. Create a focused branch from `master` (e.g. `fix/hud-overflow` or `feat/theme-catppuccin-frappe`).
2. Use clear [Conventional Commits](https://www.conventionalcommits.org/) style messages (`feat:`, `fix:`, `docs:`, `chore:`).
3. Keep PRs focused on a single concern and add unit tests for behavioral changes.
4. Fill out the PR template and attach screenshots or screen recordings for any visual or theme changes.

For security issues, please follow [`SECURITY.md`](SECURITY.md) instead of opening a public PR or issue.
