import { describe, it } from "node:test";
import assert from "node:assert/strict";
import {
  DEFAULT_SETTINGS,
  DEFAULT_SHORTCUT_TOGGLE_HUD,
  DEFAULT_SHORTCUT_TOGGLE_PAUSE,
  createKeyedCoalescer,
} from "./useSettings";

describe("DEFAULT_SETTINGS contract", () => {
  it("exposes all required v1 settings fields with safe defaults", () => {
    assert.equal(DEFAULT_SETTINGS.uppercaseLetters, true);
    assert.equal(DEFAULT_SETTINGS.chordGrouping, true);
    assert.equal(DEFAULT_SETTINGS.globalShortcutsEnabled, true);
    assert.equal(
      DEFAULT_SETTINGS.shortcutTogglePause,
      DEFAULT_SHORTCUT_TOGGLE_PAUSE,
    );
    assert.equal(
      DEFAULT_SETTINGS.shortcutToggleHud,
      DEFAULT_SHORTCUT_TOGGLE_HUD,
    );
    assert.equal(DEFAULT_SETTINGS.keyCount, 5);
    assert.equal(DEFAULT_SETTINGS.syncThemeWithSystem, true);
  });
});

describe("createKeyedCoalescer", () => {
  it("serializes same-key updates and supersedes stale intermediate calls without dropping the latest value", async () => {
    const pendingLog: Array<[string, boolean]> = [];
    const coalescer = createKeyedCoalescer((key, active) => {
      pendingLog.push([key, active]);
    });

    const executed: number[] = [];
    let releaseFirst!: () => void;

    const p1 = coalescer.enqueue("keyCount", async () => {
      executed.push(6);
      await new Promise<void>((resolve) => {
        releaseFirst = resolve;
      });
      return 6;
    });

    assert.equal(coalescer.isPending("keyCount"), true);

    // Enqueue 7, then 8, then 9 while 6 is still in flight: 7 and 8 are superseded, 9 runs next.
    const p2 = coalescer.enqueue("keyCount", async () => {
      executed.push(7);
      return 7;
    });
    const p3 = coalescer.enqueue("keyCount", async () => {
      executed.push(8);
      return 8;
    });
    const p4 = coalescer.enqueue("keyCount", async () => {
      executed.push(9);
      return 9;
    });

    releaseFirst();

    const [r1, r2, r3, r4] = await Promise.all([p1, p2, p3, p4]);
    assert.deepEqual(r1, { status: "ok", value: 6 });
    assert.deepEqual(r2, { status: "superseded" });
    assert.deepEqual(r3, { status: "superseded" });
    assert.deepEqual(r4, { status: "ok", value: 9 });
    assert.deepEqual(executed, [6, 9]);
    assert.equal(coalescer.isPending("keyCount"), false);
    assert.deepEqual(pendingLog, [
      ["keyCount", true],
      ["keyCount", false],
    ]);
  });

  it("recovers cleanly after an error and still runs the latest queued mutation", async () => {
    const coalescer = createKeyedCoalescer();
    let rejectFirst!: (reason: Error) => void;

    const p1 = coalescer.enqueue("theme", () => {
      return new Promise<string>((_resolve, reject) => {
        rejectFirst = reject;
      });
    });

    const p2 = coalescer.enqueue("theme", async () => "nord");

    rejectFirst(new Error("transient write failure"));

    const [r1, r2] = await Promise.all([p1, p2]);
    assert.equal(r1.status, "error");
    assert.deepEqual(r2, { status: "ok", value: "nord" });
    assert.equal(coalescer.isPending("theme"), false);
  });

  it("allows independent keys to execute concurrently", async () => {
    const coalescer = createKeyedCoalescer();
    const order: string[] = [];

    let releaseA!: () => void;
    const pA = coalescer.enqueue("a", async () => {
      order.push("a:start");
      await new Promise<void>((resolve) => {
        releaseA = resolve;
      });
      order.push("a:end");
      return "A";
    });

    const pB = coalescer.enqueue("b", async () => {
      order.push("b:run");
      return "B";
    });

    const rB = await pB;
    assert.deepEqual(rB, { status: "ok", value: "B" });
    assert.deepEqual(order, ["a:start", "b:run"]);

    releaseA();
    const rA = await pA;
    assert.deepEqual(rA, { status: "ok", value: "A" });
  });
});
