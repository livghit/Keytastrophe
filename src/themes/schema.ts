export const THEME_SCHEMA_VERSION = 1 as const;
export const THEME_ID_PATTERN = /^[a-z0-9][a-z0-9-]{0,47}$/;
export const MAX_CUSTOM_THEME_BYTES = 64 * 1024;

export type ThemeAppearance = "light" | "dark";
export type HudSurfaceMode = "native-glass" | "translucent" | "solid";
export type ThemeSource = "builtin" | "custom";

export interface ThemePalette {
  bg: string;
  surface: string;
  fg: string;
  fgMuted: string;
  accent: string;
  accentSecondary: string;
  border: string;
  danger: string;
}

export interface ThemeHudOverrides {
  surfaceMode?: HudSurfaceMode;
  bg?: string;
  bgFallback?: string;
  border?: string;
  highlight?: string;
  shadow?: string;
  blur?: string;
  radius?: string;
  messageFg?: string;
  controlBg?: string;
  controlFg?: string;
  controlBorder?: string;
  dangerBg?: string;
  dangerFg?: string;
  ageFadeStep?: number;
  ageMinOpacity?: number;
}

export interface ThemeKeycapVariantOverrides {
  bg?: string;
  fg?: string;
  border?: string;
  highlight?: string;
  shadow?: string;
}

export interface ThemeKeycapLatestOverrides {
  border?: string;
  glow?: string;
}

export interface ThemeKeycapBadgeOverrides {
  bg?: string;
  fg?: string;
  border?: string;
}

export interface ThemeKeycapOverrides {
  bg?: string;
  fg?: string;
  border?: string;
  highlight?: string;
  shadow?: string;
  radius?: string;
  modifier?: ThemeKeycapVariantOverrides;
  action?: ThemeKeycapVariantOverrides;
  latest?: ThemeKeycapLatestOverrides;
  badge?: ThemeKeycapBadgeOverrides;
}

export interface ThemeTypographyOverrides {
  fontFamily?: string;
  keycapWeight?: number;
  wordLetterSpacing?: string;
}

export interface ThemeUiOverrides {
  windowBg?: string;
  surface?: string;
  surfaceHover?: string;
  border?: string;
  separator?: string;
  fg?: string;
  fgMuted?: string;
  accent?: string;
  accentFg?: string;
  controlBg?: string;
  controlBgHover?: string;
  controlFg?: string;
  controlBorder?: string;
  switchOffBg?: string;
  switchThumb?: string;
  danger?: string;
  dangerFg?: string;
  success?: string;
  warning?: string;
  focusRing?: string;
}

export interface ThemeDefinition {
  $schema?: string;
  schemaVersion: 1;
  id: string;
  name: string;
  author?: string;
  description?: string;
  appearance: ThemeAppearance;
  family?: string;
  pairId?: string;
  tags?: string[];
  palette: ThemePalette;
  hud?: ThemeHudOverrides;
  keycap?: ThemeKeycapOverrides;
  typography?: ThemeTypographyOverrides;
  ui?: ThemeUiOverrides;
}

export interface ResolvedHudTokens {
  surfaceMode: HudSurfaceMode;
  bg: string;
  bgFallback: string;
  border: string;
  highlight: string;
  shadow: string;
  blur: string;
  radius: string;
  messageFg: string;
  controlBg: string;
  controlFg: string;
  controlBorder: string;
  dangerBg: string;
  dangerFg: string;
  ageFadeStep: number;
  ageMinOpacity: number;
}

export interface ResolvedKeycapVariantTokens {
  bg: string;
  fg: string;
  border: string;
  highlight: string;
  shadow: string;
}

export interface ResolvedKeycapTokens {
  bg: string;
  fg: string;
  border: string;
  highlight: string;
  shadow: string;
  radius: string;
  modifier: ResolvedKeycapVariantTokens;
  action: ResolvedKeycapVariantTokens;
  latest: {
    border: string;
    glow: string;
  };
  badge: {
    bg: string;
    fg: string;
    border: string;
  };
}

export interface ResolvedTypographyTokens {
  fontFamily: string;
  keycapWeight: number;
  wordLetterSpacing: string;
}

export interface ResolvedUiTokens {
  windowBg: string;
  surface: string;
  surfaceHover: string;
  border: string;
  separator: string;
  fg: string;
  fgMuted: string;
  accent: string;
  accentFg: string;
  controlBg: string;
  controlBgHover: string;
  controlFg: string;
  controlBorder: string;
  switchOffBg: string;
  switchThumb: string;
  danger: string;
  dangerFg: string;
  success: string;
  warning: string;
  focusRing: string;
}

export interface ResolvedTheme {
  id: string;
  name: string;
  author?: string;
  description?: string;
  appearance: ThemeAppearance;
  family?: string;
  pairId?: string;
  tags: string[];
  palette: ThemePalette;
  hud: ResolvedHudTokens;
  keycap: ResolvedKeycapTokens;
  typography: ResolvedTypographyTokens;
  ui: ResolvedUiTokens;
}

export interface ThemeEntry {
  definition: ThemeDefinition;
  resolved: ResolvedTheme;
  source: ThemeSource;
  fileName?: string;
  filePath?: string;
}

export type ThemeValidationResult =
  | { ok: true; theme: ThemeDefinition }
  | { ok: false; errors: string[] };

const DEFAULT_FONT_FAMILY =
  'system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", Inter, Helvetica, Arial, sans-serif';

const MAX_CSS_VALUE_LENGTH = 512;

// Rejects CSS injection vectors and ASCII control characters (0x00..0x1F, 0x7F).
const UNSAFE_CSS_PATTERN =
  /[\u0000-\u001f\u007f;{}]|<\/|url\s*\(|expression\s*\(|@import|javascript\s*:/i;

// Metadata strings allow normal punctuation (such as `;`, `{`, `}`) while still
// blocking ASCII control characters (0x00..0x1F, 0x7F) and `</`, matching Rust's
// `validate_metadata_string`.
const UNSAFE_METADATA_PATTERN = /[\u0000-\u001f\u007f]|<\//;

const PALETTE_KEYS: readonly (keyof ThemePalette)[] = [
  "bg",
  "surface",
  "fg",
  "fgMuted",
  "accent",
  "accentSecondary",
  "border",
  "danger",
];

const SURFACE_MODES: readonly HudSurfaceMode[] = [
  "native-glass",
  "translucent",
  "solid",
];

const APPEARANCES: readonly ThemeAppearance[] = ["light", "dark"];

/** Returns true if `value` is a safe non-empty CSS property value. */
export function isSafeCssValue(value: unknown): value is string {
  if (typeof value !== "string") {
    return false;
  }
  if (UNSAFE_CSS_PATTERN.test(value)) {
    return false;
  }
  const trimmed = value.trim();
  return trimmed.length > 0 && trimmed.length <= MAX_CSS_VALUE_LENGTH;
}

function isPlainRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function readOptionalSafeCss(
  obj: Record<string, unknown>,
  key: string,
  path: string,
  errors: string[],
): string | undefined {
  const raw = obj[key];
  if (raw === undefined) {
    return undefined;
  }
  if (!isSafeCssValue(raw)) {
    errors.push(`${path} must be a safe non-empty CSS value`);
    return undefined;
  }
  return raw.trim();
}

function readOptionalNumber(
  obj: Record<string, unknown>,
  key: string,
  path: string,
  min: number,
  max: number,
  errors: string[],
): number | undefined {
  const raw = obj[key];
  if (raw === undefined) {
    return undefined;
  }
  if (typeof raw !== "number" || !Number.isFinite(raw) || raw < min || raw > max) {
    errors.push(`${path} must be a finite number between ${min} and ${max}`);
    return undefined;
  }
  return raw;
}

function readOptionalText(
  obj: Record<string, unknown>,
  key: string,
  path: string,
  maxLength: number,
  errors: string[],
): string | undefined {
  const raw = obj[key];
  if (raw === undefined) {
    return undefined;
  }
  if (
    typeof raw !== "string" ||
    raw.trim().length === 0 ||
    raw.trim().length > maxLength ||
    UNSAFE_METADATA_PATTERN.test(raw)
  ) {
    errors.push(
      `${path} must be a safe string (1..=${maxLength} chars, no control chars or "</")`,
    );
    return undefined;
  }
  return raw.trim();
}

function validateKeycapVariant(
  raw: unknown,
  path: string,
  errors: string[],
): ThemeKeycapVariantOverrides | undefined {
  if (raw === undefined) {
    return undefined;
  }
  if (!isPlainRecord(raw)) {
    errors.push(`${path} must be an object`);
    return undefined;
  }
  const out: ThemeKeycapVariantOverrides = {};
  const bg = readOptionalSafeCss(raw, "bg", `${path}.bg`, errors);
  const fg = readOptionalSafeCss(raw, "fg", `${path}.fg`, errors);
  const border = readOptionalSafeCss(raw, "border", `${path}.border`, errors);
  const highlight = readOptionalSafeCss(raw, "highlight", `${path}.highlight`, errors);
  const shadow = readOptionalSafeCss(raw, "shadow", `${path}.shadow`, errors);
  if (bg !== undefined) out.bg = bg;
  if (fg !== undefined) out.fg = fg;
  if (border !== undefined) out.border = border;
  if (highlight !== undefined) out.highlight = highlight;
  if (shadow !== undefined) out.shadow = shadow;
  return out;
}

/**
 * Validates raw parsed JSON against the v1 single-file theme schema, enforcing
 * strict CSS value safety on every token.
 */
export function validateTheme(input: unknown): ThemeValidationResult {
  const errors: string[] = [];

  if (!isPlainRecord(input)) {
    return { ok: false, errors: ["Theme must be a JSON object"] };
  }

  if (input.schemaVersion !== THEME_SCHEMA_VERSION) {
    errors.push(`schemaVersion must be ${THEME_SCHEMA_VERSION}`);
  }

  let id = "";
  if (typeof input.id !== "string" || !THEME_ID_PATTERN.test(input.id)) {
    errors.push(
      "id must be a kebab-case slug matching ^[a-z0-9][a-z0-9-]{0,47}$",
    );
  } else {
    id = input.id;
  }

  let name = "";
  if (
    typeof input.name !== "string" ||
    input.name.trim().length === 0 ||
    input.name.trim().length > 64 ||
    UNSAFE_METADATA_PATTERN.test(input.name)
  ) {
    errors.push("name must be a safe string between 1 and 64 characters");
  } else {
    name = input.name.trim();
  }

  let appearance: ThemeAppearance = "dark";
  if (
    typeof input.appearance !== "string" ||
    !APPEARANCES.includes(input.appearance as ThemeAppearance)
  ) {
    errors.push('appearance must be "light" or "dark"');
  } else {
    appearance = input.appearance as ThemeAppearance;
  }

  let $schema: string | undefined;
  if (input.$schema !== undefined) {
    if (
      typeof input.$schema !== "string" ||
      input.$schema.trim().length === 0 ||
      input.$schema.length > 256 ||
      UNSAFE_METADATA_PATTERN.test(input.$schema)
    ) {
      errors.push("$schema must be a safe string (<= 256 chars)");
    } else {
      $schema = input.$schema.trim();
    }
  }

  const author = readOptionalText(input, "author", "author", 64, errors);
  const description = readOptionalText(
    input,
    "description",
    "description",
    160,
    errors,
  );
  const family = readOptionalText(input, "family", "family", 48, errors);

  let pairId: string | undefined;
  if (input.pairId !== undefined) {
    if (typeof input.pairId !== "string" || !THEME_ID_PATTERN.test(input.pairId)) {
      errors.push("pairId must match ^[a-z0-9][a-z0-9-]{0,47}$");
    } else {
      pairId = input.pairId;
    }
  }

  let tags: string[] | undefined;
  if (input.tags !== undefined) {
    if (!Array.isArray(input.tags) || input.tags.length > 12) {
      errors.push("tags must be an array of up to 12 strings");
    } else {
      const cleaned: string[] = [];
      for (let i = 0; i < input.tags.length; i += 1) {
        const tag = input.tags[i];
        if (
          typeof tag !== "string" ||
          tag.trim().length === 0 ||
          tag.trim().length > 24 ||
          UNSAFE_METADATA_PATTERN.test(tag)
        ) {
          errors.push(`tags[${i}] must be a safe non-empty string (<= 24 chars)`);
        } else {
          cleaned.push(tag.trim());
        }
      }
      tags = cleaned;
    }
  }

  // Palette (required 8 colors)
  const palette = {} as ThemePalette;
  if (!isPlainRecord(input.palette)) {
    errors.push("palette must be an object with all 8 required color tokens");
  } else {
    for (const key of PALETTE_KEYS) {
      const raw = input.palette[key];
      if (!isSafeCssValue(raw)) {
        errors.push(`palette.${key} must be a safe non-empty CSS color value`);
      } else {
        palette[key] = raw.trim();
      }
    }
  }

  // Optional HUD overrides
  let hud: ThemeHudOverrides | undefined;
  if (input.hud !== undefined) {
    if (!isPlainRecord(input.hud)) {
      errors.push("hud must be an object");
    } else {
      const out: ThemeHudOverrides = {};
      if (input.hud.surfaceMode !== undefined) {
        if (
          typeof input.hud.surfaceMode !== "string" ||
          !SURFACE_MODES.includes(input.hud.surfaceMode as HudSurfaceMode)
        ) {
          errors.push(
            'hud.surfaceMode must be "native-glass", "translucent", or "solid"',
          );
        } else {
          out.surfaceMode = input.hud.surfaceMode as HudSurfaceMode;
        }
      }
      const cssKeys = [
        "bg",
        "bgFallback",
        "border",
        "highlight",
        "shadow",
        "blur",
        "radius",
        "messageFg",
        "controlBg",
        "controlFg",
        "controlBorder",
        "dangerBg",
        "dangerFg",
      ] as const;
      for (const k of cssKeys) {
        const val = readOptionalSafeCss(input.hud, k, `hud.${k}`, errors);
        if (val !== undefined) out[k] = val;
      }
      const ageFadeStep = readOptionalNumber(
        input.hud,
        "ageFadeStep",
        "hud.ageFadeStep",
        0,
        0.5,
        errors,
      );
      if (ageFadeStep !== undefined) out.ageFadeStep = ageFadeStep;
      const ageMinOpacity = readOptionalNumber(
        input.hud,
        "ageMinOpacity",
        "hud.ageMinOpacity",
        0.05,
        1,
        errors,
      );
      if (ageMinOpacity !== undefined) out.ageMinOpacity = ageMinOpacity;
      hud = out;
    }
  }

  // Optional Keycap overrides
  let keycap: ThemeKeycapOverrides | undefined;
  if (input.keycap !== undefined) {
    if (!isPlainRecord(input.keycap)) {
      errors.push("keycap must be an object");
    } else {
      const out: ThemeKeycapOverrides = {};
      const cssKeys = [
        "bg",
        "fg",
        "border",
        "highlight",
        "shadow",
        "radius",
      ] as const;
      for (const k of cssKeys) {
        const val = readOptionalSafeCss(input.keycap, k, `keycap.${k}`, errors);
        if (val !== undefined) out[k] = val;
      }
      const modifier = validateKeycapVariant(
        input.keycap.modifier,
        "keycap.modifier",
        errors,
      );
      if (modifier !== undefined) out.modifier = modifier;

      const action = validateKeycapVariant(
        input.keycap.action,
        "keycap.action",
        errors,
      );
      if (action !== undefined) out.action = action;

      if (input.keycap.latest !== undefined) {
        if (!isPlainRecord(input.keycap.latest)) {
          errors.push("keycap.latest must be an object");
        } else {
          const latest: ThemeKeycapLatestOverrides = {};
          const border = readOptionalSafeCss(
            input.keycap.latest,
            "border",
            "keycap.latest.border",
            errors,
          );
          const glow = readOptionalSafeCss(
            input.keycap.latest,
            "glow",
            "keycap.latest.glow",
            errors,
          );
          if (border !== undefined) latest.border = border;
          if (glow !== undefined) latest.glow = glow;
          out.latest = latest;
        }
      }

      if (input.keycap.badge !== undefined) {
        if (!isPlainRecord(input.keycap.badge)) {
          errors.push("keycap.badge must be an object");
        } else {
          const badge: ThemeKeycapBadgeOverrides = {};
          const bg = readOptionalSafeCss(
            input.keycap.badge,
            "bg",
            "keycap.badge.bg",
            errors,
          );
          const fg = readOptionalSafeCss(
            input.keycap.badge,
            "fg",
            "keycap.badge.fg",
            errors,
          );
          const border = readOptionalSafeCss(
            input.keycap.badge,
            "border",
            "keycap.badge.border",
            errors,
          );
          if (bg !== undefined) badge.bg = bg;
          if (fg !== undefined) badge.fg = fg;
          if (border !== undefined) badge.border = border;
          out.badge = badge;
        }
      }

      keycap = out;
    }
  }

  // Optional Typography overrides
  let typography: ThemeTypographyOverrides | undefined;
  if (input.typography !== undefined) {
    if (!isPlainRecord(input.typography)) {
      errors.push("typography must be an object");
    } else {
      const out: ThemeTypographyOverrides = {};
      const fontFamily = readOptionalSafeCss(
        input.typography,
        "fontFamily",
        "typography.fontFamily",
        errors,
      );
      if (fontFamily !== undefined) out.fontFamily = fontFamily;
      const keycapWeight = readOptionalNumber(
        input.typography,
        "keycapWeight",
        "typography.keycapWeight",
        100,
        900,
        errors,
      );
      if (keycapWeight !== undefined) out.keycapWeight = keycapWeight;
      const wordLetterSpacing = readOptionalSafeCss(
        input.typography,
        "wordLetterSpacing",
        "typography.wordLetterSpacing",
        errors,
      );
      if (wordLetterSpacing !== undefined) {
        out.wordLetterSpacing = wordLetterSpacing;
      }
      typography = out;
    }
  }

  // Optional UI overrides
  let ui: ThemeUiOverrides | undefined;
  if (input.ui !== undefined) {
    if (!isPlainRecord(input.ui)) {
      errors.push("ui must be an object");
    } else {
      const out: ThemeUiOverrides = {};
      const uiKeys = [
        "windowBg",
        "surface",
        "surfaceHover",
        "border",
        "separator",
        "fg",
        "fgMuted",
        "accent",
        "accentFg",
        "controlBg",
        "controlBgHover",
        "controlFg",
        "controlBorder",
        "switchOffBg",
        "switchThumb",
        "danger",
        "dangerFg",
        "success",
        "warning",
        "focusRing",
      ] as const;
      for (const k of uiKeys) {
        const val = readOptionalSafeCss(input.ui, k, `ui.${k}`, errors);
        if (val !== undefined) out[k] = val;
      }
      ui = out;
    }
  }

  if (errors.length > 0) {
    return { ok: false, errors };
  }

  const theme: ThemeDefinition = {
    schemaVersion: 1,
    id,
    name,
    appearance,
    palette,
  };
  if ($schema !== undefined) theme.$schema = $schema;
  if (author !== undefined) theme.author = author;
  if (description !== undefined) theme.description = description;
  if (family !== undefined) theme.family = family;
  if (pairId !== undefined) theme.pairId = pairId;
  if (tags !== undefined) theme.tags = tags;
  if (hud !== undefined) theme.hud = hud;
  if (keycap !== undefined) theme.keycap = keycap;
  if (typography !== undefined) theme.typography = typography;
  if (ui !== undefined) theme.ui = ui;

  return { ok: true, theme };
}

// ── Color derivation utilities (zero external dependencies) ────────────────

interface RgbaColor {
  r: number;
  g: number;
  b: number;
  a: number;
}

function clampByte(n: number): number {
  return Math.max(0, Math.min(255, Math.round(n)));
}

function parseColor(raw: string): RgbaColor | null {
  const s = raw.trim();

  // #rgb, #rgba, #rrggbb, #rrggbbaa
  if (s.startsWith("#")) {
    const hex = s.slice(1);
    if (hex.length === 3 || hex.length === 4) {
      const r = parseInt(hex[0] + hex[0], 16);
      const g = parseInt(hex[1] + hex[1], 16);
      const b = parseInt(hex[2] + hex[2], 16);
      const a =
        hex.length === 4 ? parseInt(hex[3] + hex[3], 16) / 255 : 1;
      if ([r, g, b, a].some(Number.isNaN)) return null;
      return { r, g, b, a };
    }
    if (hex.length === 6 || hex.length === 8) {
      const r = parseInt(hex.slice(0, 2), 16);
      const g = parseInt(hex.slice(2, 4), 16);
      const b = parseInt(hex.slice(4, 6), 16);
      const a =
        hex.length === 8 ? parseInt(hex.slice(6, 8), 16) / 255 : 1;
      if ([r, g, b, a].some(Number.isNaN)) return null;
      return { r, g, b, a };
    }
    return null;
  }

  // rgb(r, g, b) / rgba(r, g, b, a) / rgb(r g b / a)
  const rgbMatch = s.match(
    /^rgba?\(\s*([\d.]+)\s*[,\s]\s*([\d.]+)\s*[,\s]\s*([\d.]+)(?:\s*[,/]\s*([\d.]+%?))?\s*\)$/i,
  );
  if (rgbMatch) {
    const r = Number(rgbMatch[1]);
    const g = Number(rgbMatch[2]);
    const b = Number(rgbMatch[3]);
    let a = 1;
    if (rgbMatch[4] !== undefined) {
      a = rgbMatch[4].endsWith("%")
        ? Number(rgbMatch[4].slice(0, -1)) / 100
        : Number(rgbMatch[4]);
    }
    if ([r, g, b, a].some(Number.isNaN)) return null;
    return {
      r: clampByte(r),
      g: clampByte(g),
      b: clampByte(b),
      a: Math.max(0, Math.min(1, a)),
    };
  }

  return null;
}

function formatAlpha(a: number): string {
  const clamped = Math.max(0, Math.min(1, a));
  return Number(clamped.toFixed(3)).toString();
}

function withAlpha(color: string, alpha: number): string {
  const parsed = parseColor(color);
  if (parsed) {
    return `rgba(${parsed.r}, ${parsed.g}, ${parsed.b}, ${formatAlpha(alpha)})`;
  }
  const pct = Math.round(Math.max(0, Math.min(1, alpha)) * 100);
  return `color-mix(in srgb, ${color} ${pct}%, transparent)`;
}

function mixColors(base: string, target: string, ratio: number): string {
  const t = Math.max(0, Math.min(1, ratio));
  const c1 = parseColor(base);
  const c2 = parseColor(target);
  if (c1 && c2) {
    const r = clampByte(c1.r + (c2.r - c1.r) * t);
    const g = clampByte(c1.g + (c2.g - c1.g) * t);
    const b = clampByte(c1.b + (c2.b - c1.b) * t);
    const a = c1.a + (c2.a - c1.a) * t;
    if (a >= 0.999) {
      return `#${r.toString(16).padStart(2, "0")}${g.toString(16).padStart(2, "0")}${b.toString(16).padStart(2, "0")}`;
    }
    return `rgba(${r}, ${g}, ${b}, ${formatAlpha(a)})`;
  }
  const pct = Math.round(t * 100);
  return `color-mix(in srgb, ${target} ${pct}%, ${base})`;
}

function srgbToLinear(channel: number): number {
  const c = channel / 255;
  return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
}

function relativeLuminance(color: RgbaColor): number {
  return (
    0.2126 * srgbToLinear(color.r) +
    0.7152 * srgbToLinear(color.g) +
    0.0722 * srgbToLinear(color.b)
  );
}

/** Picks dark or light foreground with higher WCAG contrast ratio against `bg`. */
function contrastText(
  bg: string,
  darkInk = "#11111b",
  lightInk = "#ffffff",
): string {
  const parsed = parseColor(bg);
  if (!parsed) {
    return lightInk;
  }
  const lumBg = relativeLuminance(parsed);
  const lumDark = relativeLuminance(
    parseColor(darkInk) ?? { r: 17, g: 17, b: 27, a: 1 },
  );
  const lumLight = relativeLuminance(
    parseColor(lightInk) ?? { r: 255, g: 255, b: 255, a: 1 },
  );
  const contrastDark = (Math.max(lumBg, lumDark) + 0.05) / (Math.min(lumBg, lumDark) + 0.05);
  const contrastLight = (Math.max(lumBg, lumLight) + 0.05) / (Math.min(lumBg, lumLight) + 0.05);
  return contrastDark >= contrastLight ? darkInk : lightInk;
}

/**
 * Resolves a validated `ThemeDefinition` into a complete set of semantic tokens,
 * smartly deriving any omitted `hud`, `keycap`, `typography`, and `ui` values
 * from the 8-color `palette` + `appearance`.
 */
export function resolveTheme(def: ThemeDefinition): ResolvedTheme {
  const { palette, appearance } = def;
  const isDark = appearance === "dark";
  const surfaceMode: HudSurfaceMode = def.hud?.surfaceMode ?? "translucent";

  const defaultHudBg =
    surfaceMode === "native-glass"
      ? "transparent"
      : surfaceMode === "solid"
        ? palette.bg
        : withAlpha(palette.bg, isDark ? 0.88 : 0.86);

  const hud: ResolvedHudTokens = {
    surfaceMode,
    bg: def.hud?.bg ?? defaultHudBg,
    bgFallback: def.hud?.bgFallback ?? withAlpha(palette.bg, 0.96),
    border: def.hud?.border ?? palette.border,
    highlight:
      def.hud?.highlight ??
      (isDark ? "rgba(255, 255, 255, 0.08)" : "rgba(255, 255, 255, 0.72)"),
    shadow:
      def.hud?.shadow ??
      (isDark
        ? "0 12px 32px rgba(0, 0, 0, 0.45)"
        : "0 10px 28px rgba(0, 0, 0, 0.14)"),
    blur: def.hud?.blur ?? (surfaceMode === "translucent" ? "18px" : "0px"),
    radius: def.hud?.radius ?? "25px",
    messageFg: def.hud?.messageFg ?? palette.fgMuted,
    controlBg:
      def.hud?.controlBg ?? withAlpha(palette.surface, isDark ? 0.85 : 0.9),
    controlFg: def.hud?.controlFg ?? palette.fgMuted,
    controlBorder: def.hud?.controlBorder ?? palette.border,
    dangerBg: def.hud?.dangerBg ?? palette.danger,
    dangerFg:
      def.hud?.dangerFg ?? contrastText(palette.danger, "#11111b", "#ffffff"),
    ageFadeStep: def.hud?.ageFadeStep ?? 0.11,
    ageMinOpacity: def.hud?.ageMinOpacity ?? 0.34,
  };

  const defaultKeycapShadow = isDark
    ? `0 2px 0 ${mixColors(palette.bg, "#000000", 0.38)}, 0 3px 8px rgba(0, 0, 0, 0.34)`
    : `0 1.5px 0 ${mixColors(palette.bg, "#000000", 0.18)}, 0 2px 6px rgba(0, 0, 0, 0.08)`;

  const baseKeycapShadow = def.keycap?.shadow ?? defaultKeycapShadow;

  const keycap: ResolvedKeycapTokens = {
    bg: def.keycap?.bg ?? palette.surface,
    fg: def.keycap?.fg ?? palette.fg,
    border: def.keycap?.border ?? palette.border,
    highlight:
      def.keycap?.highlight ??
      (isDark ? "rgba(255, 255, 255, 0.10)" : "rgba(255, 255, 255, 0.85)"),
    shadow: baseKeycapShadow,
    radius: def.keycap?.radius ?? "11px",
    modifier: {
      bg:
        def.keycap?.modifier?.bg ??
        withAlpha(palette.accent, isDark ? 0.2 : 0.14),
      fg: def.keycap?.modifier?.fg ?? palette.accent,
      border:
        def.keycap?.modifier?.border ??
        withAlpha(palette.accent, isDark ? 0.4 : 0.34),
      highlight:
        def.keycap?.modifier?.highlight ??
        withAlpha(palette.accent, isDark ? 0.22 : 0.26),
      shadow: def.keycap?.modifier?.shadow ?? baseKeycapShadow,
    },
    action: {
      bg:
        def.keycap?.action?.bg ??
        withAlpha(palette.accentSecondary, isDark ? 0.16 : 0.12),
      fg: def.keycap?.action?.fg ?? palette.accentSecondary,
      border:
        def.keycap?.action?.border ??
        withAlpha(palette.accentSecondary, isDark ? 0.34 : 0.28),
      highlight:
        def.keycap?.action?.highlight ??
        withAlpha(palette.accentSecondary, isDark ? 0.18 : 0.22),
      shadow: def.keycap?.action?.shadow ?? baseKeycapShadow,
    },
    latest: {
      border:
        def.keycap?.latest?.border ??
        withAlpha(palette.accent, isDark ? 0.65 : 0.55),
      glow:
        def.keycap?.latest?.glow ??
        `0 0 12px ${withAlpha(palette.accent, isDark ? 0.24 : 0.18)}`,
    },
    badge: {
      bg: def.keycap?.badge?.bg ?? palette.accent,
      fg:
        def.keycap?.badge?.fg ??
        contrastText(palette.accent, "#11111b", "#ffffff"),
      border: def.keycap?.badge?.border ?? "transparent",
    },
  };

  const typography: ResolvedTypographyTokens = {
    fontFamily: def.typography?.fontFamily ?? DEFAULT_FONT_FAMILY,
    keycapWeight: def.typography?.keycapWeight ?? 500,
    wordLetterSpacing: def.typography?.wordLetterSpacing ?? "0.01em",
  };

  const uiAccent = def.ui?.accent ?? palette.accent;
  const uiDanger = def.ui?.danger ?? palette.danger;

  const ui: ResolvedUiTokens = {
    windowBg: def.ui?.windowBg ?? palette.bg,
    surface: def.ui?.surface ?? mixColors(palette.bg, palette.surface, 0.55),
    surfaceHover: def.ui?.surfaceHover ?? palette.surface,
    border: def.ui?.border ?? palette.border,
    separator:
      def.ui?.separator ?? withAlpha(palette.fg, isDark ? 0.09 : 0.1),
    fg: def.ui?.fg ?? palette.fg,
    fgMuted: def.ui?.fgMuted ?? palette.fgMuted,
    accent: uiAccent,
    accentFg:
      def.ui?.accentFg ?? contrastText(uiAccent, "#11111b", "#ffffff"),
    controlBg: def.ui?.controlBg ?? palette.surface,
    controlBgHover:
      def.ui?.controlBgHover ??
      mixColors(palette.surface, palette.fg, isDark ? 0.1 : 0.06),
    controlFg: def.ui?.controlFg ?? palette.fg,
    controlBorder: def.ui?.controlBorder ?? palette.border,
    switchOffBg:
      def.ui?.switchOffBg ??
      mixColors(palette.surface, palette.fg, isDark ? 0.2 : 0.18),
    switchThumb: def.ui?.switchThumb ?? "#ffffff",
    danger: uiDanger,
    dangerFg:
      def.ui?.dangerFg ?? contrastText(uiDanger, "#11111b", "#ffffff"),
    success: def.ui?.success ?? (isDark ? "#34d399" : "#16a34a"),
    warning: def.ui?.warning ?? (isDark ? "#fbbf24" : "#d97706"),
    focusRing: def.ui?.focusRing ?? uiAccent,
  };

  return {
    id: def.id,
    name: def.name,
    author: def.author,
    description: def.description,
    appearance,
    family: def.family,
    pairId: def.pairId,
    tags: def.tags ?? [],
    palette: { ...palette },
    hud,
    keycap,
    typography,
    ui,
  };
}

/**
 * Generates a starter single-file theme definition that only requires the 8
 * core palette colors; all other tokens derive automatically.
 */
export function createMinimalThemeTemplate(
  overrides: Partial<Omit<ThemeDefinition, "palette" | "schemaVersion">> & {
    palette?: Partial<ThemePalette>;
  } = {},
): ThemeDefinition {
  const appearance: ThemeAppearance = overrides.appearance ?? "dark";
  const isDark = appearance === "dark";

  const basePalette: ThemePalette = isDark
    ? {
        bg: "#161821",
        surface: "#232736",
        fg: "#e6e9f2",
        fgMuted: "#949db5",
        accent: "#7c9cff",
        accentSecondary: "#6ad5c8",
        border: "rgba(230, 233, 242, 0.14)",
        danger: "#f87171",
      }
    : {
        bg: "#f5f6fa",
        surface: "#ffffff",
        fg: "#1f2430",
        fgMuted: "#60697d",
        accent: "#3b6df6",
        accentSecondary: "#0e9f8a",
        border: "rgba(31, 36, 48, 0.12)",
        danger: "#dc2626",
      };

  return {
    ...(overrides.$schema ? { $schema: overrides.$schema } : {}),
    schemaVersion: 1,
    id: overrides.id ?? "my-custom-theme",
    name: overrides.name ?? "My Custom Theme",
    author: overrides.author ?? "You",
    description:
      overrides.description ??
      "A single-file custom theme for Keytastrophe.",
    appearance,
    ...(overrides.family ? { family: overrides.family } : {}),
    ...(overrides.pairId ? { pairId: overrides.pairId } : {}),
    ...(overrides.tags ? { tags: overrides.tags } : { tags: ["custom"] }),
    palette: {
      ...basePalette,
      ...overrides.palette,
    },
    hud: overrides.hud ?? {
      surfaceMode: "translucent",
    },
    ...(overrides.keycap ? { keycap: overrides.keycap } : {}),
    ...(overrides.typography ? { typography: overrides.typography } : {}),
    ...(overrides.ui ? { ui: overrides.ui } : {}),
  };
}
