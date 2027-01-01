import { describe, it } from "node:test";
import assert from "node:assert/strict";
import {
  formatChord,
  formatKey,
  isModifierRawKey,
  normalizeModifierList,
  type KeyLabelStyle,
  type Platform,
} from "./keycaps";

const PLATFORMS: readonly Platform[] = ["macos", "windows", "linux"];
const LABEL_STYLES: readonly KeyLabelStyle[] = ["auto", "symbols", "text"];

describe("isModifierRawKey", () => {
  it("identifies every canonical modifier emitted by macOS and rdev backends", () => {
    const modifiers = [
      "Command",
      "Super",
      "Shift",
      "Option",
      "Alt",
      "Control",
      "Fn",
      "Caps Lock",
    ];
    for (const key of modifiers) {
      assert.equal(isModifierRawKey(key), true, `Expected ${key} to be a modifier`);
      for (const platform of PLATFORMS) {
        for (const labelStyle of LABEL_STYLES) {
          const formatted = formatKey(key, { platform, labelStyle });
          assert.equal(formatted.isModifier, true);
          assert.equal(formatted.category, "modifier");
        }
      }
    }
  });

  it("returns false for action, function, and character keys", () => {
    const nonModifiers = [
      "Return",
      "Delete",
      "Forward Delete",
      "Tab",
      "Escape",
      "Esc",
      "Space",
      "Up",
      "Down",
      "Left",
      "Right",
      "Home",
      "End",
      "Page Up",
      "Page Down",
      "Insert",
      "Print Screen",
      "Scroll Lock",
      "Pause",
      "Num Lock",
      "Clear",
      "Help",
      "F1",
      "F12",
      "F20",
      "a",
      "K",
      "7",
      "/",
      "",
    ];
    for (const key of nonModifiers) {
      assert.equal(
        isModifierRawKey(key),
        false,
        `Expected ${JSON.stringify(key)} not to be a modifier`,
      );
      assert.equal(formatKey(key).isModifier, false);
    }
  });
});

describe("formatKey — symbols style across all platforms", () => {
  it("renders Mac glyphs regardless of platform", () => {
    const expected: ReadonlyArray<[string, string, "symbol" | "word", "modifier" | "action"]> = [
      ["Command", "⌘", "symbol", "modifier"],
      ["Super", "⌘", "symbol", "modifier"],
      ["Shift", "⇧", "symbol", "modifier"],
      ["Option", "⌥", "symbol", "modifier"],
      ["Alt", "⌥", "symbol", "modifier"],
      ["Control", "⌃", "symbol", "modifier"],
      ["Caps Lock", "⇪", "symbol", "modifier"],
      ["Fn", "fn", "word", "modifier"],
      ["Return", "↩", "symbol", "action"],
      ["Delete", "⌫", "symbol", "action"],
      ["Forward Delete", "⌦", "symbol", "action"],
      ["Tab", "⇥", "symbol", "action"],
      ["Escape", "⎋", "symbol", "action"],
      ["Esc", "⎋", "symbol", "action"],
      ["Space", "␣", "symbol", "action"],
      ["Up", "↑", "symbol", "action"],
      ["Down", "↓", "symbol", "action"],
      ["Left", "←", "symbol", "action"],
      ["Right", "→", "symbol", "action"],
      ["Home", "↖", "symbol", "action"],
      ["End", "↘", "symbol", "action"],
      ["Page Up", "⇞", "symbol", "action"],
      ["Page Down", "⇟", "symbol", "action"],
      ["Clear", "⌧", "symbol", "action"],
    ];

    for (const platform of PLATFORMS) {
      for (const [raw, label, kind, category] of expected) {
        const res = formatKey(raw, { platform, labelStyle: "symbols" });
        assert.equal(res.label, label, `${platform}: ${raw} label`);
        assert.equal(res.kind, kind, `${platform}: ${raw} kind`);
        assert.equal(res.category, category, `${platform}: ${raw} category`);
        assert.equal(res.isModifier, category === "modifier");
        assert.ok(res.ariaLabel.length > 0, `${platform}: ${raw} ariaLabel`);
      }
    }
  });
});

describe("formatKey — text style across macos, windows, and linux", () => {
  it("formats platform-appropriate clean text labels", () => {
    // Meta & Alt keys adapt per platform
    assert.deepEqual(
      formatKey("Command", { platform: "macos", labelStyle: "text" }),
      {
        label: "Cmd",
        kind: "word",
        category: "modifier",
        ariaLabel: "Command",
        isModifier: true,
      },
    );
    assert.deepEqual(
      formatKey("Super", { platform: "windows", labelStyle: "text" }),
      {
        label: "Win",
        kind: "word",
        category: "modifier",
        ariaLabel: "Windows",
        isModifier: true,
      },
    );
    assert.deepEqual(
      formatKey("Super", { platform: "linux", labelStyle: "text" }),
      {
        label: "Super",
        kind: "word",
        category: "modifier",
        ariaLabel: "Super",
        isModifier: true,
      },
    );
    assert.deepEqual(
      formatKey("Option", { platform: "macos", labelStyle: "text" }),
      {
        label: "Opt",
        kind: "word",
        category: "modifier",
        ariaLabel: "Option",
        isModifier: true,
      },
    );
    assert.deepEqual(
      formatKey("Alt", { platform: "windows", labelStyle: "text" }),
      {
        label: "Alt",
        kind: "word",
        category: "modifier",
        ariaLabel: "Alt",
        isModifier: true,
      },
    );
    assert.deepEqual(
      formatKey("Alt", { platform: "linux", labelStyle: "text" }),
      {
        label: "Alt",
        kind: "word",
        category: "modifier",
        ariaLabel: "Alt",
        isModifier: true,
      },
    );

    const sharedTextCases: ReadonlyArray<[string, string, "modifier" | "action"]> = [
      ["Shift", "Shift", "modifier"],
      ["Control", "Ctrl", "modifier"],
      ["Fn", "Fn", "modifier"],
      ["Caps Lock", "Caps", "modifier"],
      ["Return", "Enter", "action"],
      ["Delete", "Bksp", "action"],
      ["Forward Delete", "Del", "action"],
      ["Tab", "Tab", "action"],
      ["Escape", "Esc", "action"],
      ["Space", "Space", "action"],
      ["Up", "Up", "action"],
      ["Down", "Down", "action"],
      ["Left", "Left", "action"],
      ["Right", "Right", "action"],
      ["Home", "Home", "action"],
      ["End", "End", "action"],
      ["Page Up", "PgUp", "action"],
      ["Page Down", "PgDn", "action"],
      ["Clear", "Clear", "action"],
    ];

    for (const platform of PLATFORMS) {
      for (const [raw, expectedLabel, category] of sharedTextCases) {
        const res = formatKey(raw, { platform, labelStyle: "text" });
        assert.equal(res.label, expectedLabel, `${platform} text: ${raw}`);
        assert.equal(res.kind, "word");
        assert.equal(res.category, category);
      }
    }
  });
});

describe("formatKey — auto style across macos, windows, and linux", () => {
  it("uses Mac glyphs on macOS and OS-native labels on Windows and Linux", () => {
    // macOS auto === symbols
    assert.equal(formatKey("Command", { platform: "macos", labelStyle: "auto" }).label, "⌘");
    assert.equal(formatKey("Shift", { platform: "macos", labelStyle: "auto" }).label, "⇧");
    assert.equal(formatKey("Option", { platform: "macos", labelStyle: "auto" }).label, "⌥");
    assert.equal(formatKey("Control", { platform: "macos", labelStyle: "auto" }).label, "⌃");
    assert.equal(formatKey("Return", { platform: "macos", labelStyle: "auto" }).label, "↩");
    assert.equal(formatKey("Delete", { platform: "macos", labelStyle: "auto" }).label, "⌫");
    assert.equal(formatKey("Forward Delete", { platform: "macos", labelStyle: "auto" }).label, "⌦");
    assert.equal(formatKey("Tab", { platform: "macos", labelStyle: "auto" }).label, "⇥");
    assert.equal(formatKey("Escape", { platform: "macos", labelStyle: "auto" }).label, "⎋");
    assert.equal(formatKey("Space", { platform: "macos", labelStyle: "auto" }).label, "␣");
    assert.equal(formatKey("Delete", { platform: "macos", labelStyle: "auto" }).ariaLabel, "Delete");
    assert.equal(formatKey("Forward Delete", { platform: "macos", labelStyle: "auto" }).ariaLabel, "Forward Delete");

    // Windows auto
    assert.equal(formatKey("Super", { platform: "windows", labelStyle: "auto" }).label, "Win");
    assert.equal(formatKey("Alt", { platform: "windows", labelStyle: "auto" }).label, "Alt");
    assert.equal(formatKey("Control", { platform: "windows", labelStyle: "auto" }).label, "Ctrl");
    assert.equal(formatKey("Return", { platform: "windows", labelStyle: "auto" }).label, "Enter");
    assert.equal(formatKey("Delete", { platform: "windows", labelStyle: "auto" }).label, "Bksp");
    assert.equal(formatKey("Delete", { platform: "windows", labelStyle: "auto" }).ariaLabel, "Backspace");
    assert.equal(formatKey("Forward Delete", { platform: "windows", labelStyle: "auto" }).label, "Del");
    assert.equal(formatKey("Forward Delete", { platform: "windows", labelStyle: "auto" }).ariaLabel, "Delete");
    assert.equal(formatKey("Space", { platform: "windows", labelStyle: "auto" }).label, "Space");
    assert.equal(formatKey("Up", { platform: "windows", labelStyle: "auto" }).label, "↑");
    assert.equal(formatKey("Up", { platform: "windows", labelStyle: "auto" }).kind, "symbol");

    // Linux auto
    assert.equal(formatKey("Super", { platform: "linux", labelStyle: "auto" }).label, "Super");
    assert.equal(formatKey("Alt", { platform: "linux", labelStyle: "auto" }).label, "Alt");
    assert.equal(formatKey("Control", { platform: "linux", labelStyle: "auto" }).label, "Ctrl");
    assert.equal(formatKey("Return", { platform: "linux", labelStyle: "auto" }).label, "Enter");
    assert.equal(formatKey("Escape", { platform: "linux", labelStyle: "auto" }).label, "Esc");
    assert.equal(formatKey("Left", { platform: "linux", labelStyle: "auto" }).label, "←");
  });
});

describe("formatKey — function keys F1–F20, system keys, aliases, and characters", () => {
  it("classifies all function keys F1 through F20 including F16–F20", () => {
    for (let n = 1; n <= 20; n += 1) {
      const raw = `F${n}`;
      for (const platform of PLATFORMS) {
        for (const labelStyle of LABEL_STYLES) {
          assert.deepEqual(formatKey(raw, { platform, labelStyle }), {
            label: raw,
            kind: "word",
            category: "function",
            ariaLabel: raw,
            isModifier: false,
          });
        }
      }
    }
  });

  it("handles Clear, Help, Insert, Print Screen, Scroll Lock, Pause, and Num Lock", () => {
    const cases: ReadonlyArray<[string, string, string]> = [
      ["Insert", "Ins", "Insert"],
      ["Print Screen", "PrtSc", "Print Screen"],
      ["Scroll Lock", "ScrLk", "Scroll Lock"],
      ["Pause", "Pause", "Pause"],
      ["Num Lock", "NumLk", "Num Lock"],
      ["Help", "Help", "Help"],
    ];

    for (const [raw, label, ariaLabel] of cases) {
      for (const platform of PLATFORMS) {
        for (const labelStyle of LABEL_STYLES) {
          assert.deepEqual(formatKey(raw, { platform, labelStyle }), {
            label,
            kind: "word",
            category: "action",
            ariaLabel,
            isModifier: false,
          });
        }
      }
    }

    assert.deepEqual(formatKey("Clear", { platform: "macos", labelStyle: "auto" }), {
      label: "⌧",
      kind: "symbol",
      category: "action",
      ariaLabel: "Clear",
      isModifier: false,
    });
    assert.deepEqual(formatKey("Clear", { platform: "windows", labelStyle: "auto" }), {
      label: "Clear",
      kind: "word",
      category: "action",
      ariaLabel: "Clear",
      isModifier: false,
    });
    assert.deepEqual(formatKey("Clear", { platform: "macos", labelStyle: "text" }), {
      label: "Clear",
      kind: "word",
      category: "action",
      ariaLabel: "Clear",
      isModifier: false,
    });
  });

  it("normalizes macOS arrow glyphs and raw control character aliases", () => {
    // macos.rs emits ← → ↑ ↓ and Esc
    assert.deepEqual(formatKey("←", { platform: "macos", labelStyle: "text" }), {
      label: "Left",
      kind: "word",
      category: "action",
      ariaLabel: "Left Arrow",
      isModifier: false,
    });
    assert.deepEqual(formatKey("→", { platform: "macos", labelStyle: "symbols" }), {
      label: "→",
      kind: "symbol",
      category: "action",
      ariaLabel: "Right Arrow",
      isModifier: false,
    });
    assert.deepEqual(formatKey("↑", { platform: "windows", labelStyle: "text" }), {
      label: "Up",
      kind: "word",
      category: "action",
      ariaLabel: "Up Arrow",
      isModifier: false,
    });
    assert.deepEqual(formatKey("↓", { platform: "linux", labelStyle: "text" }), {
      label: "Down",
      kind: "word",
      category: "action",
      ariaLabel: "Down Arrow",
      isModifier: false,
    });
    assert.equal(formatKey("Esc", { platform: "macos", labelStyle: "symbols" }).label, "⎋");

    // Control char aliases
    assert.equal(formatKey(" ", { platform: "windows", labelStyle: "text" }).label, "Space");
    assert.equal(formatKey("\r", { platform: "macos", labelStyle: "symbols" }).label, "↩");
    assert.equal(formatKey("\n", { platform: "linux", labelStyle: "auto" }).label, "Enter");
    assert.equal(formatKey("\t", { platform: "macos", labelStyle: "symbols" }).label, "⇥");
    assert.equal(formatKey("\b", { platform: "windows", labelStyle: "auto" }).label, "Bksp");
    assert.equal(formatKey("\u007f", { platform: "macos", labelStyle: "auto" }).label, "⌫");
    assert.equal(formatKey("\u001b", { platform: "linux", labelStyle: "auto" }).label, "Esc");
  });

  it("formats regular ASCII, shifted, punctuation, and non-ASCII character keys", () => {
    const singleChars = ["a", "K", "0", "9", "!", "[", "/", "ö", "§", "€"];
    for (const ch of singleChars) {
      for (const labelStyle of LABEL_STYLES) {
        assert.deepEqual(formatKey(ch, { platform: "macos", labelStyle }), {
          label: ch,
          kind: "symbol",
          category: "char",
          ariaLabel: ch,
          isModifier: false,
        });
      }
    }

    // Multi-character unknown tokens fall back cleanly to word chars
    assert.deepEqual(formatKey("F21", { platform: "macos", labelStyle: "auto" }), {
      label: "F21",
      kind: "word",
      category: "char",
      ariaLabel: "F21",
      isModifier: false,
    });
    assert.deepEqual(formatKey("MediaPlay", { platform: "linux", labelStyle: "auto" }), {
      label: "MediaPlay",
      kind: "word",
      category: "char",
      ariaLabel: "MediaPlay",
      isModifier: false,
    });
  });

  it("respects uppercaseLetters option and renders multi-codepoint emoji as single symbols", () => {
    assert.equal(
      formatKey("a", { platform: "macos", uppercaseLetters: true }).label,
      "A",
    );
    assert.equal(
      formatKey("ö", { platform: "macos", uppercaseLetters: true }).label,
      "Ö",
    );
    assert.equal(
      formatKey("a", { platform: "macos", uppercaseLetters: false }).label,
      "a",
    );
    // Multi-codepoint graphemes (variation selector, regional flag, ZWJ) stay symbol-sized
    assert.equal(formatKey("❤️", { platform: "macos" }).kind, "symbol");
    assert.equal(formatKey("🇺🇸", { platform: "macos" }).kind, "symbol");
    assert.equal(formatKey("👨‍👩‍👧‍👦", { platform: "macos" }).kind, "symbol");
  });

  it("orders and formats shortcut chords cleanly across platforms and styles", () => {
    assert.deepEqual(
      normalizeModifierList(["Command", "Shift", "Control", "Option", "Alt"]),
      ["Control", "Option", "Shift", "Command"],
    );

    const macChord = formatChord("k", ["Command", "Shift"], {
      platform: "macos",
      labelStyle: "auto",
      uppercaseLetters: true,
    });
    assert.deepEqual(
      macChord.modifiers.map((m) => m.label),
      ["⇧", "⌘"],
    );
    assert.equal(macChord.main.label, "K");
    assert.equal(macChord.separator, "");
    assert.equal(macChord.ariaLabel, "Shift + Command + K");
    assert.equal(macChord.isWordLike, false);

    const winChord = formatChord("c", ["Control", "Shift"], {
      platform: "windows",
      labelStyle: "auto",
      uppercaseLetters: true,
    });
    assert.deepEqual(
      winChord.modifiers.map((m) => m.label),
      ["Ctrl", "Shift"],
    );
    assert.equal(winChord.main.label, "C");
    assert.equal(winChord.separator, "+");
    assert.equal(winChord.ariaLabel, "Control + Shift + C");
    assert.equal(winChord.isWordLike, true);
  });
});
