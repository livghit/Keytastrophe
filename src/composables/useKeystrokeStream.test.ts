import { describe, it } from "node:test";
import assert from "node:assert/strict";
import {
  CHORD_UPGRADE_WINDOW_MS,
  REPEAT_COLLAPSE_WINDOW_MS,
  computeRemainingAutoHideMs,
  filterVisibleModifiers,
  parseStreamEvent,
  reduceKeystrokeBuffer,
  type Keystroke,
  type KeystrokeReduceConfig,
} from "./useKeystrokeStream";

const DEFAULT_CFG: KeystrokeReduceConfig = {
  maxKeys: 5,
  collapseRepeats: true,
  showModifiers: true,
  chordGrouping: true,
};

function makeAlloc() {
  let id = 1;
  return () => id++;
}

describe("parseStreamEvent", () => {
  it("parses flat key events with optional modifiers", () => {
    assert.deepEqual(
      parseStreamEvent({ kind: "key", data: "c", modifiers: ["Command"] }),
      { kind: "key", key: "c", modifiers: ["Command"] },
    );
    assert.deepEqual(parseStreamEvent({ kind: "key", data: "Return" }), {
      kind: "key",
      key: "Return",
      modifiers: [],
    });
  });

  it("parses nested key payload variants and error events defensively", () => {
    assert.deepEqual(
      parseStreamEvent({
        kind: "key",
        data: { key: "k", modifiers: ["Shift", "Command"] },
      }),
      { kind: "key", key: "k", modifiers: ["Shift", "Command"] },
    );
    assert.deepEqual(
      parseStreamEvent({ kind: "error", data: "Permission denied" }),
      { kind: "error", message: "Permission denied" },
    );
    assert.equal(parseStreamEvent(null), null);
  });
});

describe("reduceKeystrokeBuffer — chord grouping & modifier handling", () => {
  it("groups held Command + C then V into crisp chords ⌘C ⌘V", () => {
    const alloc = makeAlloc();
    let keys: Keystroke[] = [];

    // Press Command alone -> appears immediately
    keys = reduceKeystrokeBuffer(keys, "Command", [], DEFAULT_CFG, 1000, alloc).keys;
    assert.equal(keys.length, 1);
    assert.equal(keys[0].raw, "Command");
    assert.deepEqual(keys[0].modifiers, []);

    // Press C while holding Command -> upgrades trailing standalone Command into ⌘C
    keys = reduceKeystrokeBuffer(
      keys,
      "c",
      ["Command"],
      DEFAULT_CFG,
      1100,
      alloc,
    ).keys;
    assert.equal(keys.length, 1);
    assert.equal(keys[0].raw, "c");
    assert.deepEqual(keys[0].modifiers, ["Command"]);

    // Press V while still holding Command -> appends ⌘V beside ⌘C
    keys = reduceKeystrokeBuffer(
      keys,
      "v",
      ["Command"],
      DEFAULT_CFG,
      1300,
      alloc,
    ).keys;
    assert.equal(keys.length, 2);
    assert.equal(keys[0].raw, "c");
    assert.deepEqual(keys[0].modifiers, ["Command"]);
    assert.equal(keys[1].raw, "v");
    assert.deepEqual(keys[1].modifiers, ["Command"]);
  });

  it("upgrades multiple preceding standalone modifiers into a single multi-mod chord", () => {
    const alloc = makeAlloc();
    let keys: Keystroke[] = [];

    keys = reduceKeystrokeBuffer(keys, "Command", [], DEFAULT_CFG, 1000, alloc).keys;
    keys = reduceKeystrokeBuffer(keys, "Shift", [], DEFAULT_CFG, 1050, alloc).keys;
    assert.equal(keys.length, 2);

    keys = reduceKeystrokeBuffer(
      keys,
      "k",
      ["Command", "Shift"],
      DEFAULT_CFG,
      1120,
      alloc,
    ).keys;
    assert.equal(keys.length, 1);
    assert.equal(keys[0].raw, "k");
    assert.deepEqual(keys[0].modifiers, ["Shift", "Command"]);
  });

  it("keeps standalone modifier taps visible when showModifiers is true and hides them when false", () => {
    const alloc = makeAlloc();
    const shown = reduceKeystrokeBuffer([], "Command", [], DEFAULT_CFG, 1000, alloc);
    assert.equal(shown.changed, true);
    assert.equal(shown.keys.length, 1);

    const hiddenCfg: KeystrokeReduceConfig = { ...DEFAULT_CFG, showModifiers: false };
    const hidden = reduceKeystrokeBuffer([], "Command", [], hiddenCfg, 1000, alloc);
    assert.equal(hidden.changed, false);
    assert.equal(hidden.keys.length, 0);

    // Non-Shift shortcut chords still preserve modifiers when chordGrouping is on
    const chord = reduceKeystrokeBuffer([], "c", ["Command"], hiddenCfg, 1100, alloc);
    assert.equal(chord.keys.length, 1);
    assert.deepEqual(chord.keys[0].modifiers, ["Command"]);

    // Bare Shift on a typed letter is omitted when showModifiers is off
    const shiftedChar = reduceKeystrokeBuffer([], "A", ["Shift"], hiddenCfg, 1200, alloc);
    assert.equal(shiftedChar.keys.length, 1);
    assert.deepEqual(shiftedChar.keys[0].modifiers, []);
  });

  it("disables chord grouping cleanly when chordGrouping is false", () => {
    const alloc = makeAlloc();
    const flatCfg: KeystrokeReduceConfig = { ...DEFAULT_CFG, chordGrouping: false };
    let keys: Keystroke[] = [];

    keys = reduceKeystrokeBuffer(keys, "Command", [], flatCfg, 1000, alloc).keys;
    keys = reduceKeystrokeBuffer(keys, "c", ["Command"], flatCfg, 1100, alloc).keys;

    assert.equal(keys.length, 2);
    assert.equal(keys[0].raw, "Command");
    assert.equal(keys[1].raw, "c");
    assert.deepEqual(keys[1].modifiers, []);
  });

  it("excludes Caps Lock from chord modifiers and respects chord upgrade timeout", () => {
    const alloc = makeAlloc();
    let keys: Keystroke[] = [];

    keys = reduceKeystrokeBuffer(keys, "Command", [], DEFAULT_CFG, 1000, alloc).keys;
    // After the upgrade window expires, the earlier standalone modifier stays intact.
    keys = reduceKeystrokeBuffer(
      keys,
      "c",
      ["Command", "Caps Lock"],
      DEFAULT_CFG,
      1000 + CHORD_UPGRADE_WINDOW_MS + 100,
      alloc,
    ).keys;

    assert.equal(keys.length, 2);
    assert.equal(keys[0].raw, "Command");
    assert.deepEqual(keys[1].modifiers, ["Command"]);
  });
});

describe("reduceKeystrokeBuffer — repeat collapsing & maxKeys trimming", () => {
  it("collapses identical keys and identical chords within the repeat window", () => {
    const alloc = makeAlloc();
    let keys: Keystroke[] = [];

    keys = reduceKeystrokeBuffer(keys, "z", ["Command"], DEFAULT_CFG, 1000, alloc).keys;
    keys = reduceKeystrokeBuffer(keys, "z", ["Command"], DEFAULT_CFG, 1200, alloc).keys;
    assert.equal(keys.length, 1);
    assert.equal(keys[0].count, 2);
    assert.equal(keys[0].pulse, 1);

    // Same letter without Command does NOT collapse into ⌘Z
    keys = reduceKeystrokeBuffer(keys, "z", [], DEFAULT_CFG, 1400, alloc).keys;
    assert.equal(keys.length, 2);
    assert.equal(keys[1].count, 1);

    // Pressing past the repeat window starts a fresh keycap
    keys = reduceKeystrokeBuffer(
      keys,
      "z",
      [],
      DEFAULT_CFG,
      1400 + REPEAT_COLLAPSE_WINDOW_MS + 50,
      alloc,
    ).keys;
    assert.equal(keys.length, 3);
    assert.equal(keys[2].count, 1);
  });

  it("trims oldest entries to maxKeys", () => {
    const alloc = makeAlloc();
    const cfg: KeystrokeReduceConfig = {
      ...DEFAULT_CFG,
      maxKeys: 3,
      collapseRepeats: false,
    };
    let keys: Keystroke[] = [];
    for (const ch of ["a", "b", "c", "d", "e"]) {
      keys = reduceKeystrokeBuffer(keys, ch, [], cfg, 1000, alloc).keys;
    }
    assert.deepEqual(
      keys.map((k) => k.raw),
      ["c", "d", "e"],
    );
  });

  it("computes remaining auto-hide delay and filters standalone modifiers without dropping grouped chords", () => {
    const alloc = makeAlloc();
    let keys: Keystroke[] = [];
    keys = reduceKeystrokeBuffer(keys, "Command", [], DEFAULT_CFG, 1000, alloc).keys;
    keys = reduceKeystrokeBuffer(keys, "c", ["Command"], DEFAULT_CFG, 1100, alloc).keys;
    keys = reduceKeystrokeBuffer(keys, "Shift", [], DEFAULT_CFG, 1200, alloc).keys;
    keys = reduceKeystrokeBuffer(keys, "a", [], DEFAULT_CFG, 1500, alloc).keys;

    // Auto-hide disabled or empty buffer -> null
    assert.equal(computeRemainingAutoHideMs(keys, 0, 2000), null);
    assert.equal(computeRemainingAutoHideMs([], 3000, 2000), null);
    // 500ms elapsed since latest key (1500 -> 2000) out of 3000ms -> 2500ms remaining
    assert.equal(computeRemainingAutoHideMs(keys, 3000, 2000), 2500);
    // Past deadline -> 0 (clear immediately)
    assert.equal(computeRemainingAutoHideMs(keys, 1500, 4000), 0);

    // Toggling showModifiers off removes standalone Shift while preserving ⌘C and a
    const filtered = filterVisibleModifiers(keys, false);
    assert.deepEqual(
      filtered.map((k) => ({ raw: k.raw, modifiers: k.modifiers })),
      [
        { raw: "c", modifiers: ["Command"] },
        { raw: "a", modifiers: [] },
      ],
    );
  });
});
