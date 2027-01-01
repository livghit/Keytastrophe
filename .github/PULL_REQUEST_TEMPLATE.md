## Summary

<!-- Briefly describe what this PR changes and why. -->

## Related Issue

<!-- Fixes #123 / Closes #123 (if applicable) -->

## Type of Change

- [ ] Bug fix
- [ ] New feature
- [ ] Built-in theme (`src/themes/builtin/<id>.json`)
- [ ] Documentation / CI / packaging
- [ ] Refactor / chore

## Verification Checklist

- [ ] `bun run check` passes
- [ ] `bun test` passes
- [ ] `bun run build` passes
- [ ] `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check` passes
- [ ] `cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings` passes
- [ ] `cargo test --manifest-path src-tauri/Cargo.toml --locked` passes
- [ ] If touching `src-tauri/src/listener/macos.rs`: verified zero off-main-thread Carbon TIS/TSM calls
- [ ] If changing UI/HUD/themes: attached before/after screenshot(s) below

## Screenshots / Notes

<!-- Drag and drop screenshots or add any reviewer notes here. -->
