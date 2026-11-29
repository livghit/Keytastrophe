/** How a key name from the listener is drawn on a keycap. */
export interface Keycap {
  /** What is printed on the keycap: a glyph such as ⌘, or a short word. */
  text: string;
  /** Full key name for assistive tech and tooltips. */
  name: string;
  /** Glyphs are set large; words are set small, like a Mac keyboard. */
  kind: "glyph" | "word";
  wide: boolean;
}

type KeycapStyle = Pick<Keycap, "text"> & Partial<Pick<Keycap, "kind" | "wide">>;

// Names sent by the macOS listener, mapped to the symbols macOS menus use.
const NAMED_KEYS: Record<string, KeycapStyle> = {
  Command: { text: "⌘" },
  Shift: { text: "⇧" },
  Option: { text: "⌥" },
  Control: { text: "⌃" },
  "Caps Lock": { text: "⇪" },
  Fn: { text: "fn", kind: "word" },
  Return: { text: "↩" },
  Tab: { text: "⇥" },
  Space: { text: "space", kind: "word", wide: true },
  Delete: { text: "⌫" },
  "Forward Delete": { text: "⌦" },
  Esc: { text: "esc", kind: "word" },
  Home: { text: "↖" },
  End: { text: "↘" },
  "Page Up": { text: "⇞" },
  "Page Down": { text: "⇟" },
};

// rdev (Windows/Linux) reports some keys as the characters they type.
const CHARACTER_ALIASES: Record<string, string> = {
  " ": "Space",
  "\r": "Return",
  "\n": "Return",
  "\t": "Tab",
  "\b": "Delete",
  "\u007f": "Delete",
  "\u001b": "Esc",
};

export function toKeycap(label: string): Keycap {
  const name = CHARACTER_ALIASES[label] ?? label;
  const named = NAMED_KEYS[name];

  if (named) {
    return { name, kind: "glyph", wide: false, ...named };
  }

  const isSingleCharacter = [...name].length === 1;
  return {
    text: name,
    name,
    kind: isSingleCharacter ? "glyph" : "word",
    wide: false,
  };
}
