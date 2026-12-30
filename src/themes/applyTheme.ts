import { invoke } from "@tauri-apps/api/core";
import type { ResolvedTheme } from "./schema";

export interface ApplyThemeOptions {
  /**
   * When true, tells the Rust backend to enable/disable native window glass
   * effects (`set_hud_surface_mode`) to match `resolved.hud.surfaceMode`.
   */
  syncNativeSurface?: boolean;
}

/** Complete list of `--st-*` CSS custom properties set by `themeToCssVars`. */
export const REQUIRED_CSS_VAR_NAMES = [
  "--st-hud-bg",
  "--st-hud-bg-fallback",
  "--st-hud-border",
  "--st-hud-highlight",
  "--st-hud-shadow",
  "--st-hud-blur",
  "--st-hud-radius",
  "--st-hud-message-fg",
  "--st-hud-control-bg",
  "--st-hud-control-fg",
  "--st-hud-control-border",
  "--st-hud-danger-bg",
  "--st-hud-danger-fg",
  "--st-hud-age-fade-step",
  "--st-hud-age-min-opacity",
  "--st-key-bg",
  "--st-key-fg",
  "--st-key-border",
  "--st-key-highlight",
  "--st-key-shadow",
  "--st-key-radius",
  "--st-key-mod-bg",
  "--st-key-mod-fg",
  "--st-key-mod-border",
  "--st-key-mod-highlight",
  "--st-key-mod-shadow",
  "--st-key-act-bg",
  "--st-key-act-fg",
  "--st-key-act-border",
  "--st-key-act-highlight",
  "--st-key-act-shadow",
  "--st-key-latest-border",
  "--st-key-latest-glow",
  "--st-key-badge-bg",
  "--st-key-badge-fg",
  "--st-key-badge-border",
  "--st-font-family",
  "--st-key-weight",
  "--st-key-word-spacing",
  "--st-ui-window-bg",
  "--st-ui-surface",
  "--st-ui-surface-hover",
  "--st-ui-border",
  "--st-ui-separator",
  "--st-ui-fg",
  "--st-ui-fg-muted",
  "--st-ui-accent",
  "--st-ui-accent-fg",
  "--st-ui-control-bg",
  "--st-ui-control-bg-hover",
  "--st-ui-control-fg",
  "--st-ui-control-border",
  "--st-ui-switch-off-bg",
  "--st-ui-switch-thumb",
  "--st-ui-danger",
  "--st-ui-danger-fg",
  "--st-ui-success",
  "--st-ui-warning",
  "--st-ui-focus-ring",
] as const;

export type ThemeCssVarName = (typeof REQUIRED_CSS_VAR_NAMES)[number];

/**
 * Pure conversion from a `ResolvedTheme` to all `--st-*` CSS custom properties.
 * Usable both globally on `:root` and inline on scoped preview cards.
 */
export function themeToCssVars(
  resolved: ResolvedTheme,
): Record<ThemeCssVarName, string> {
  const { hud, keycap, typography, ui } = resolved;

  return {
    "--st-hud-bg": hud.bg,
    "--st-hud-bg-fallback": hud.bgFallback,
    "--st-hud-border": hud.border,
    "--st-hud-highlight": hud.highlight,
    "--st-hud-shadow": hud.shadow,
    "--st-hud-blur": hud.blur,
    "--st-hud-radius": hud.radius,
    "--st-hud-message-fg": hud.messageFg,
    "--st-hud-control-bg": hud.controlBg,
    "--st-hud-control-fg": hud.controlFg,
    "--st-hud-control-border": hud.controlBorder,
    "--st-hud-danger-bg": hud.dangerBg,
    "--st-hud-danger-fg": hud.dangerFg,
    "--st-hud-age-fade-step": String(hud.ageFadeStep),
    "--st-hud-age-min-opacity": String(hud.ageMinOpacity),

    "--st-key-bg": keycap.bg,
    "--st-key-fg": keycap.fg,
    "--st-key-border": keycap.border,
    "--st-key-highlight": keycap.highlight,
    "--st-key-shadow": keycap.shadow,
    "--st-key-radius": keycap.radius,

    "--st-key-mod-bg": keycap.modifier.bg,
    "--st-key-mod-fg": keycap.modifier.fg,
    "--st-key-mod-border": keycap.modifier.border,
    "--st-key-mod-highlight": keycap.modifier.highlight,
    "--st-key-mod-shadow": keycap.modifier.shadow,

    "--st-key-act-bg": keycap.action.bg,
    "--st-key-act-fg": keycap.action.fg,
    "--st-key-act-border": keycap.action.border,
    "--st-key-act-highlight": keycap.action.highlight,
    "--st-key-act-shadow": keycap.action.shadow,

    "--st-key-latest-border": keycap.latest.border,
    "--st-key-latest-glow": keycap.latest.glow,

    "--st-key-badge-bg": keycap.badge.bg,
    "--st-key-badge-fg": keycap.badge.fg,
    "--st-key-badge-border": keycap.badge.border,

    "--st-font-family": typography.fontFamily,
    "--st-key-weight": String(typography.keycapWeight),
    "--st-key-word-spacing": typography.wordLetterSpacing,

    "--st-ui-window-bg": ui.windowBg,
    "--st-ui-surface": ui.surface,
    "--st-ui-surface-hover": ui.surfaceHover,
    "--st-ui-border": ui.border,
    "--st-ui-separator": ui.separator,
    "--st-ui-fg": ui.fg,
    "--st-ui-fg-muted": ui.fgMuted,
    "--st-ui-accent": ui.accent,
    "--st-ui-accent-fg": ui.accentFg,
    "--st-ui-control-bg": ui.controlBg,
    "--st-ui-control-bg-hover": ui.controlBgHover,
    "--st-ui-control-fg": ui.controlFg,
    "--st-ui-control-border": ui.controlBorder,
    "--st-ui-switch-off-bg": ui.switchOffBg,
    "--st-ui-switch-thumb": ui.switchThumb,
    "--st-ui-danger": ui.danger,
    "--st-ui-danger-fg": ui.dangerFg,
    "--st-ui-success": ui.success,
    "--st-ui-warning": ui.warning,
    "--st-ui-focus-ring": ui.focusRing,
  };
}

export function parsePixelRadius(radius: string): number | undefined {
  const trimmed = radius.trim();
  if (/^0+(?:\.0+)?$/.test(trimmed)) {
    return 0;
  }

  const pxMatch = trimmed.match(/^(\d+(?:\.\d+)?)px$/i);
  if (pxMatch) {
    const parsed = Number(pxMatch[1]);
    return Number.isFinite(parsed) ? parsed : undefined;
  }

  const remMatch = trimmed.match(/^(\d+(?:\.\d+)?)r?em$/i);
  if (remMatch) {
    const parsed = Number(remMatch[1]) * 16;
    return Number.isFinite(parsed) ? parsed : undefined;
  }

  const pctMatch = trimmed.match(/^(\d+(?:\.\d+)?)%$/);
  if (pctMatch) {
    const pct = Number(pctMatch[1]);
    if (Number.isFinite(pct)) {
      if (pct <= 0) return 0;
      if (pct >= 50) return 9999;
    }
  }

  return undefined;
}

/**
 * Applies a `ResolvedTheme` to `document.documentElement` (`:root`) and
 * optionally syncs the native HUD window surface effect with Rust.
 */
export function applyThemeToDocument(
  resolved: ResolvedTheme,
  options: ApplyThemeOptions = {},
): void {
  if (typeof document !== "undefined") {
    const root = document.documentElement;
    const vars = themeToCssVars(resolved);

    for (const [name, value] of Object.entries(vars)) {
      root.style.setProperty(name, value);
    }

    root.dataset.theme = resolved.id;
    root.dataset.themeAppearance = resolved.appearance;
    root.dataset.hudSurface = resolved.hud.surfaceMode;
    root.style.colorScheme = resolved.appearance;
  }

  if (options.syncNativeSurface) {
    const radius = parsePixelRadius(resolved.hud.radius);
    void invoke<void>("set_hud_surface_mode", {
      surfaceMode: resolved.hud.surfaceMode,
      ...(radius !== undefined ? { radius } : {}),
      appearance: resolved.appearance,
    }).catch(() => {
      // Safe no-op outside Tauri or before backend command availability.
    });
  }
}
