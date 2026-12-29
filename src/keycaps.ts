import type { KeyLabelStyle, PlatformName } from "./composables/useSettings";

export type Platform = PlatformName;
export type { KeyLabelStyle };

export type KeycapKind = "symbol" | "word";
export type KeycapCategory = "modifier" | "action" | "function" | "char";

export interface FormatKeyOptions {
  platform?: Platform;
  labelStyle?: KeyLabelStyle;
}

export interface FormattedKeycap {
  label: string;
  kind: KeycapKind;
  category: KeycapCategory;
  ariaLabel: string;
  isModifier: boolean;
}

/** Legacy shape retained for backwards compatibility with pre-v1 consumers. */
export interface Keycap {
  text: string;
  name: string;
  kind: "glyph" | "word";
  wide: boolean;
}

interface LabelSpec {
  label: string;
  kind: KeycapKind;
}

interface KeyDefinition {
  category: "modifier" | "action";
  ariaLabel: string | ((platform: Platform) => string);
  symbol: LabelSpec;
  text: LabelSpec | ((platform: Platform) => LabelSpec);
  /** Optional OS-native label for `auto` on Windows/Linux; defaults to `text`. */
  osNative?: LabelSpec | ((platform: Platform) => LabelSpec);
}

const RAW_ALIASES: Readonly<Record<string, string>> = {
  " ": "Space",
  "\r": "Return",
  "\n": "Return",
  "\t": "Tab",
  "\b": "Delete",
  "\u007f": "Delete",
  "\u001b": "Escape",
  Esc: "Escape",
  "↑": "Up",
  "↓": "Down",
  "←": "Left",
  "→": "Right",
};

const MODIFIER_CANONICAL_KEYS = new Set<string>([
  "Command",
  "Super",
  "Shift",
  "Option",
  "Alt",
  "Control",
  "Fn",
  "Caps Lock",
]);

const FUNCTION_KEY_PATTERN = /^F([1-9]|1[0-9]|20)$/;

const META_DEFINITION: KeyDefinition = {
  category: "modifier",
  ariaLabel: (platform) =>
    platform === "macos"
      ? "Command"
      : platform === "windows"
        ? "Windows"
        : "Super",
  symbol: { label: "⌘", kind: "symbol" },
  text: (platform) => ({
    label:
      platform === "macos" ? "Cmd" : platform === "windows" ? "Win" : "Super",
    kind: "word",
  }),
};

const ALT_DEFINITION: KeyDefinition = {
  category: "modifier",
  ariaLabel: (platform) => (platform === "macos" ? "Option" : "Alt"),
  symbol: { label: "⌥", kind: "symbol" },
  text: (platform) => ({
    label: platform === "macos" ? "Opt" : "Alt",
    kind: "word",
  }),
};

const NAMED_KEY_DEFINITIONS: Readonly<Record<string, KeyDefinition>> = {
  // Modifiers
  Command: META_DEFINITION,
  Super: META_DEFINITION,
  Shift: {
    category: "modifier",
    ariaLabel: "Shift",
    symbol: { label: "⇧", kind: "symbol" },
    text: { label: "Shift", kind: "word" },
  },
  Option: ALT_DEFINITION,
  Alt: ALT_DEFINITION,
  Control: {
    category: "modifier",
    ariaLabel: "Control",
    symbol: { label: "⌃", kind: "symbol" },
    text: { label: "Ctrl", kind: "word" },
  },
  Fn: {
    category: "modifier",
    ariaLabel: "Fn",
    symbol: { label: "fn", kind: "word" },
    text: { label: "Fn", kind: "word" },
  },
  "Caps Lock": {
    category: "modifier",
    ariaLabel: "Caps Lock",
    symbol: { label: "⇪", kind: "symbol" },
    text: { label: "Caps", kind: "word" },
  },

  // Primary action keys
  Return: {
    category: "action",
    ariaLabel: (platform) => (platform === "macos" ? "Return" : "Enter"),
    symbol: { label: "↩", kind: "symbol" },
    text: { label: "Enter", kind: "word" },
  },
  Delete: {
    category: "action",
    ariaLabel: (platform) => (platform === "macos" ? "Delete" : "Backspace"),
    symbol: { label: "⌫", kind: "symbol" },
    text: { label: "Bksp", kind: "word" },
  },
  "Forward Delete": {
    category: "action",
    ariaLabel: (platform) =>
      platform === "macos" ? "Forward Delete" : "Delete",
    symbol: { label: "⌦", kind: "symbol" },
    text: { label: "Del", kind: "word" },
  },
  Tab: {
    category: "action",
    ariaLabel: "Tab",
    symbol: { label: "⇥", kind: "symbol" },
    text: { label: "Tab", kind: "word" },
  },
  Escape: {
    category: "action",
    ariaLabel: "Escape",
    symbol: { label: "⎋", kind: "symbol" },
    text: { label: "Esc", kind: "word" },
  },
  Space: {
    category: "action",
    ariaLabel: "Space",
    symbol: { label: "␣", kind: "symbol" },
    text: { label: "Space", kind: "word" },
  },

  // Navigation & arrow keys
  Up: {
    category: "action",
    ariaLabel: "Up Arrow",
    symbol: { label: "↑", kind: "symbol" },
    text: { label: "Up", kind: "word" },
    osNative: { label: "↑", kind: "symbol" },
  },
  Down: {
    category: "action",
    ariaLabel: "Down Arrow",
    symbol: { label: "↓", kind: "symbol" },
    text: { label: "Down", kind: "word" },
    osNative: { label: "↓", kind: "symbol" },
  },
  Left: {
    category: "action",
    ariaLabel: "Left Arrow",
    symbol: { label: "←", kind: "symbol" },
    text: { label: "Left", kind: "word" },
    osNative: { label: "←", kind: "symbol" },
  },
  Right: {
    category: "action",
    ariaLabel: "Right Arrow",
    symbol: { label: "→", kind: "symbol" },
    text: { label: "Right", kind: "word" },
    osNative: { label: "→", kind: "symbol" },
  },
  Home: {
    category: "action",
    ariaLabel: "Home",
    symbol: { label: "↖", kind: "symbol" },
    text: { label: "Home", kind: "word" },
  },
  End: {
    category: "action",
    ariaLabel: "End",
    symbol: { label: "↘", kind: "symbol" },
    text: { label: "End", kind: "word" },
  },
  "Page Up": {
    category: "action",
    ariaLabel: "Page Up",
    symbol: { label: "⇞", kind: "symbol" },
    text: { label: "PgUp", kind: "word" },
  },
  "Page Down": {
    category: "action",
    ariaLabel: "Page Down",
    symbol: { label: "⇟", kind: "symbol" },
    text: { label: "PgDn", kind: "word" },
  },

  // System & keypad keys
  Insert: {
    category: "action",
    ariaLabel: "Insert",
    symbol: { label: "Ins", kind: "word" },
    text: { label: "Ins", kind: "word" },
  },
  "Print Screen": {
    category: "action",
    ariaLabel: "Print Screen",
    symbol: { label: "PrtSc", kind: "word" },
    text: { label: "PrtSc", kind: "word" },
  },
  "Scroll Lock": {
    category: "action",
    ariaLabel: "Scroll Lock",
    symbol: { label: "ScrLk", kind: "word" },
    text: { label: "ScrLk", kind: "word" },
  },
  Pause: {
    category: "action",
    ariaLabel: "Pause",
    symbol: { label: "Pause", kind: "word" },
    text: { label: "Pause", kind: "word" },
  },
  "Num Lock": {
    category: "action",
    ariaLabel: "Num Lock",
    symbol: { label: "NumLk", kind: "word" },
    text: { label: "NumLk", kind: "word" },
  },
  Clear: {
    category: "action",
    ariaLabel: "Clear",
    symbol: { label: "⌧", kind: "symbol" },
    text: { label: "Clear", kind: "word" },
  },
  Help: {
    category: "action",
    ariaLabel: "Help",
    symbol: { label: "Help", kind: "word" },
    text: { label: "Help", kind: "word" },
  },
};

function normalizeRawKey(raw: string): string {
  return RAW_ALIASES[raw] ?? raw;
}

function detectRuntimePlatform(): Platform {
  if (typeof document !== "undefined") {
    const attr = document.documentElement?.dataset?.platform;
    if (attr === "macos" || attr === "windows" || attr === "linux") {
      return attr;
    }
  }
  if (typeof navigator !== "undefined") {
    const ua = navigator.userAgent;
    if (/Windows/i.test(ua)) {
      return "windows";
    }
    if (/Linux/i.test(ua) && !/Macintosh|Mac OS X/i.test(ua)) {
      return "linux";
    }
  }
  return "macos";
}

function resolveLabelSpec(
  spec: LabelSpec | ((platform: Platform) => LabelSpec),
  platform: Platform,
): LabelSpec {
  return typeof spec === "function" ? spec(platform) : spec;
}

/**
 * Returns `true` when `raw` represents a modifier key emitted by the macOS or
 * Windows/Linux backend (`Command`, `Super`, `Shift`, `Option`, `Alt`,
 * `Control`, `Fn`, `Caps Lock`).
 */
export function isModifierRawKey(raw: string): boolean {
  return MODIFIER_CANONICAL_KEYS.has(normalizeRawKey(raw));
}

/**
 * Formats a canonical keystroke emitted by the native listener into a themed
 * keycap descriptor respecting the active platform and label style.
 */
export function formatKey(
  raw: string,
  options?: FormatKeyOptions,
): FormattedKeycap {
  const platform = options?.platform ?? detectRuntimePlatform();
  const labelStyle = options?.labelStyle ?? "auto";
  const canonical = normalizeRawKey(raw);

  const named = NAMED_KEY_DEFINITIONS[canonical];
  if (named) {
    const ariaLabel =
      typeof named.ariaLabel === "function"
        ? named.ariaLabel(platform)
        : named.ariaLabel;

    let resolved: LabelSpec;
    if (labelStyle === "symbols") {
      resolved = named.symbol;
    } else if (labelStyle === "text") {
      resolved = resolveLabelSpec(named.text, platform);
    } else if (platform === "macos") {
      resolved = named.symbol;
    } else {
      resolved = resolveLabelSpec(named.osNative ?? named.text, platform);
    }

    return {
      label: resolved.label,
      kind: resolved.kind,
      category: named.category,
      ariaLabel,
      isModifier: named.category === "modifier",
    };
  }

  if (FUNCTION_KEY_PATTERN.test(canonical)) {
    return {
      label: canonical,
      kind: "word",
      category: "function",
      ariaLabel: canonical,
      isModifier: false,
    };
  }

  const isSingleCharacter = [...canonical].length === 1;
  return {
    label: canonical,
    kind: isSingleCharacter ? "symbol" : "word",
    category: "char",
    ariaLabel: canonical,
    isModifier: false,
  };
}

/** Backwards-compatible adapter for legacy callers expecting `toKeycap`. */
export function toKeycap(raw: string, options?: FormatKeyOptions): Keycap {
  const formatted = formatKey(raw, options);
  const canonical = normalizeRawKey(raw);
  return {
    text: formatted.label,
    name: formatted.ariaLabel,
    kind: formatted.kind === "symbol" ? "glyph" : "word",
    wide: canonical === "Space" && formatted.kind === "word",
  };
}
