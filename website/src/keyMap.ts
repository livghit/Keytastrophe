import {
  formatKey,
  isModifierRawKey,
  type FormattedKeycap,
  type KeyLabelStyle,
  type Platform,
} from "../../src/keycaps";

export { formatKey, isModifierRawKey };
export type { FormattedKeycap, KeyLabelStyle, Platform };

export interface RawStrokeEvent {
  id: number;
  raw: string;
  timestamp: number;
  chordGroup: number;
}

export interface DisplayKeycap extends FormattedKeycap {
  id: string;
  raw: string;
  count: number;
  pulse: number;
  age: number;
  wide: boolean;
  chordStart: boolean;
  spokenLabel: string;
}

export interface DemoStep {
  raw: string;
  delayMs: number;
  newChord?: boolean;
}

export interface CuratedShortcut {
  id: string;
  /** Compact button legend shown in the shortcut bar */
  caption: string;
  /** Human-readable name for tooltips & accessibility */
  title: string;
  /** Keycap tokens previewed on the button */
  tokens: readonly string[][];
  /** Keystroke timeline played into the live HUD */
  steps: readonly DemoStep[];
}

export const REPEAT_COLLAPSE_WINDOW_MS = 2200;

export const CURATED_SHORTCUTS: readonly CuratedShortcut[] = [
  {
    id: "cmd-palette",
    caption: "Command Palette",
    title: "Play Command + Shift + P",
    tokens: [["⌘", "⇧", "P"]],
    steps: [
      { raw: "Command", delayMs: 0, newChord: true },
      { raw: "Shift", delayMs: 55 },
      { raw: "P", delayMs: 115 },
    ],
  },
  {
    id: "copy-paste",
    caption: "Copy & Paste",
    title: "Play Command + C then Command + V",
    tokens: [
      ["⌘", "C"],
      ["⌘", "V"],
    ],
    steps: [
      { raw: "Command", delayMs: 0, newChord: true },
      { raw: "C", delayMs: 65 },
      { raw: "Command", delayMs: 250, newChord: true },
      { raw: "V", delayMs: 320 },
    ],
  },
  {
    id: "devtools",
    caption: "DevTools",
    title: "Play Option + Command + I",
    tokens: [["⌥", "⌘", "I"]],
    steps: [
      { raw: "Option", delayMs: 0, newChord: true },
      { raw: "Command", delayMs: 55 },
      { raw: "I", delayMs: 115 },
    ],
  },
  {
    id: "reopen-tab",
    caption: "New Terminal",
    title: "Play Control + Shift + T",
    tokens: [["⌃", "⇧", "T"]],
    steps: [
      { raw: "Control", delayMs: 0, newChord: true },
      { raw: "Shift", delayMs: 55 },
      { raw: "T", delayMs: 115 },
    ],
  },
  {
    id: "delete-line",
    caption: "Delete ×3",
    title: "Play Command + Delete repeated 3 times to demonstrate repeat badges",
    tokens: [["⌘", "⌫"]],
    steps: [
      { raw: "Command", delayMs: 0, newChord: true },
      { raw: "Delete", delayMs: 65 },
      { raw: "Delete", delayMs: 195 },
      { raw: "Delete", delayMs: 325 },
    ],
  },
  {
    id: "f12",
    caption: "Inspect",
    title: "Play F12 (click repeatedly to watch ×2, ×3 repeat collapse)",
    tokens: [["F12"]],
    steps: [{ raw: "F12", delayMs: 0, newChord: true }],
  },
];

const SPECIAL_KEY_MAP: Readonly<Record<string, string>> = {
  Meta: "Command",
  OS: "Command",
  Shift: "Shift",
  Alt: "Option",
  Control: "Control",
  CapsLock: "Caps Lock",
  Enter: "Return",
  Backspace: "Delete",
  Delete: "Forward Delete",
  Tab: "Tab",
  Escape: "Escape",
  " ": "Space",
  ArrowUp: "Up",
  ArrowDown: "Down",
  ArrowLeft: "Left",
  ArrowRight: "Right",
  Home: "Home",
  End: "End",
  PageUp: "Page Up",
  PageDown: "Page Down",
  Insert: "Insert",
  PrintScreen: "Print Screen",
  ScrollLock: "Scroll Lock",
  Pause: "Pause",
  NumLock: "Num Lock",
  Clear: "Clear",
  Help: "Help",
};

const CODE_KEY_FALLBACK: Readonly<Record<string, string>> = {
  Backquote: "`",
  Minus: "-",
  Equal: "=",
  BracketLeft: "[",
  BracketRight: "]",
  Backslash: "\\",
  Semicolon: ";",
  Quote: "'",
  Comma: ",",
  Period: ".",
  Slash: "/",
};

/**
 * Converts a browser `KeyboardEvent` into Keytastrophe's canonical key string
 * matching `src/keycaps.ts`. Returns `null` for dead/unidentified keys.
 */
export function keyboardEventToCanonicalKey(event: KeyboardEvent): string | null {
  const special = SPECIAL_KEY_MAP[event.key];
  if (special) {
    return special;
  }

  if (/^F([1-9]|1[0-9]|20)$/i.test(event.key)) {
    return event.key.toUpperCase();
  }

  // On macOS, Option + Letter produces dead/composed glyphs (e.g. Option+I -> "Dead" or "ˆ").
  // Fall back to `event.code` so shortcuts like ⌥ ⌘ I display cleanly as "I".
  if (event.altKey || event.metaKey || event.ctrlKey) {
    if (event.code.startsWith("Key") && event.code.length === 4) {
      return event.code.slice(3).toUpperCase();
    }
    if (event.code.startsWith("Digit") && event.code.length === 6) {
      return event.code.slice(5);
    }
    const mapped = CODE_KEY_FALLBACK[event.code];
    if (mapped) {
      return mapped;
    }
  }

  if (event.key === "Dead" || event.key === "Unidentified" || event.key === "Process") {
    return null;
  }

  if ([...event.key].length === 1) {
    return /^[a-z]$/.test(event.key) ? event.key.toUpperCase() : event.key;
  }

  return null;
}

/**
 * Projects raw keystroke events into visible, collapsed/expanded keycaps with
 * repeat counts, chord grouping boundaries, and age opacity metadata.
 */
export function buildDisplayKeycaps(
  events: readonly RawStrokeEvent[],
  options: {
    maxKeys: number;
    collapseRepeats: boolean;
    labelStyle: KeyLabelStyle;
    platform?: Platform;
  },
): DisplayKeycap[] {
  interface CollapsedItem {
    id: string;
    raw: string;
    count: number;
    pulse: number;
    timestamp: number;
    chordGroup: number;
  }

  const collapsed: CollapsedItem[] = [];

  for (const event of events) {
    const prev = collapsed[collapsed.length - 1];
    const canCollapse =
      options.collapseRepeats &&
      prev !== undefined &&
      prev.raw === event.raw &&
      !isModifierRawKey(event.raw) &&
      event.timestamp - prev.timestamp <= REPEAT_COLLAPSE_WINDOW_MS;

    if (canCollapse) {
      prev.count += 1;
      prev.pulse += 1;
      prev.timestamp = event.timestamp;
    } else {
      collapsed.push({
        id: `k-${event.id}`,
        raw: event.raw,
        count: 1,
        pulse: 0,
        timestamp: event.timestamp,
        chordGroup: event.chordGroup,
      });
    }
  }

  const visible = collapsed.slice(-Math.max(1, options.maxKeys));
  const total = visible.length;
  const platform = options.platform ?? "macos";

  return visible.map((item, idx) => {
    const formatted = formatKey(item.raw, {
      platform,
      labelStyle: options.labelStyle,
    });
    const prev = idx > 0 ? visible[idx - 1] : undefined;
    const chordStart = prev !== undefined && prev.chordGroup !== item.chordGroup;
    const spokenLabel =
      item.count > 1
        ? `${formatted.ariaLabel}, ${item.count} times`
        : formatted.ariaLabel;

    return {
      ...formatted,
      id: item.id,
      raw: item.raw,
      count: item.count,
      pulse: item.pulse,
      age: total - 1 - idx,
      wide: (item.raw === "Space" || item.raw === " ") && formatted.kind === "word",
      chordStart,
      spokenLabel,
    };
  });
}
