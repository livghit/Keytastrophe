import {
  onBeforeUnmount,
  onMounted,
  ref,
  toValue,
  watch,
  type MaybeRefOrGetter,
  type Ref,
} from "vue";
import { Channel, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  getModifierFamily,
  isModifierRawKey,
  normalizeModifierList,
} from "../keycaps";

export type RawStreamEvent =
  | { kind: "key"; data: string; modifiers?: string[] }
  | { kind: "key"; data: { key: string; modifiers?: string[] }; modifiers?: string[] }
  | { kind: "error"; data: string };

export type ParsedStreamEvent =
  | { kind: "key"; key: string; modifiers: string[] }
  | { kind: "error"; message: string };

export interface Keystroke {
  id: number;
  raw: string;
  modifiers: string[];
  count: number;
  pulse: number;
  timestamp: number;
}

export type StreamStatus = "starting" | "listening" | "error";

export interface UseKeystrokeStreamOptions {
  maxKeys: MaybeRefOrGetter<number>;
  autoHideMs: MaybeRefOrGetter<number>;
  collapseRepeats: MaybeRefOrGetter<boolean>;
  showModifiers: MaybeRefOrGetter<boolean>;
  chordGrouping?: MaybeRefOrGetter<boolean>;
}

export interface KeystrokeReduceConfig {
  maxKeys: number;
  collapseRepeats: boolean;
  showModifiers: boolean;
  chordGrouping: boolean;
}

export interface UseKeystrokeStreamReturn {
  keys: Ref<Keystroke[]>;
  status: Ref<StreamStatus>;
  error: Ref<string | null>;
  secureInputActive: Ref<boolean>;
  clear: () => void;
  retry: () => Promise<void>;
}

export const REPEAT_COLLAPSE_WINDOW_MS = 2000;
export const CHORD_UPGRADE_WINDOW_MS = 2500;

/**
 * Defensively parses stream events emitted by Rust across both flat
 * (`{ kind: "key", data: "c", modifiers: ["Command"] }`) and nested payload
 * variants.
 */
export function parseStreamEvent(event: unknown): ParsedStreamEvent | null {
  if (typeof event !== "object" || event === null) {
    return null;
  }
  const record = event as Record<string, unknown>;
  if (record.kind === "error") {
    return {
      kind: "error",
      message: typeof record.data === "string" ? record.data : String(record.data ?? ""),
    };
  }
  if (record.kind === "key") {
    if (typeof record.data === "string") {
      const modifiers = Array.isArray(record.modifiers)
        ? record.modifiers.filter((m): m is string => typeof m === "string")
        : [];
      return { kind: "key", key: record.data, modifiers };
    }
    if (typeof record.data === "object" && record.data !== null) {
      const inner = record.data as Record<string, unknown>;
      const key =
        typeof inner.key === "string"
          ? inner.key
          : typeof inner.raw === "string"
            ? inner.raw
            : "";
      const rawMods = Array.isArray(inner.modifiers)
        ? inner.modifiers
        : Array.isArray(record.modifiers)
          ? record.modifiers
          : [];
      const modifiers = rawMods.filter((m): m is string => typeof m === "string");
      return { kind: "key", key, modifiers };
    }
  }
  return null;
}

function sameModifiers(a: readonly string[], b: readonly string[]): boolean {
  if (a.length !== b.length) {
    return false;
  }
  for (let i = 0; i < a.length; i += 1) {
    if (a[i] !== b[i]) {
      return false;
    }
  }
  return true;
}

/**
 * Pure keystroke buffer reducer supporting standalone modifiers, grouped
 * shortcut chords (`⌘C`, `⌘V`, `⌘⇧K`), and repeat collapsing (`×N`).
 */
export function reduceKeystrokeBuffer(
  current: readonly Keystroke[],
  raw: string,
  rawModifiers: readonly string[],
  config: KeystrokeReduceConfig,
  now: number,
  allocId: () => number,
): { keys: Keystroke[]; changed: boolean } {
  if (!raw) {
    return { keys: [...current], changed: false };
  }

  const max = Math.max(1, config.maxKeys);
  const isMod = isModifierRawKey(raw);

  if (isMod) {
    if (!config.showModifiers) {
      return { keys: [...current], changed: false };
    }

    const latest = current[current.length - 1];
    if (
      config.collapseRepeats &&
      latest &&
      latest.raw === raw &&
      latest.modifiers.length === 0 &&
      now - latest.timestamp <= REPEAT_COLLAPSE_WINDOW_MS
    ) {
      const updated: Keystroke = {
        ...latest,
        count: latest.count + 1,
        pulse: latest.pulse + 1,
        timestamp: now,
      };
      return {
        keys: [...current.slice(0, -1), updated].slice(-max),
        changed: true,
      };
    }

    return {
      keys: [
        ...current,
        {
          id: allocId(),
          raw,
          modifiers: [],
          count: 1,
          pulse: 0,
          timestamp: now,
        },
      ].slice(-max),
      changed: true,
    };
  }

  // Non-modifier key press: resolve effective chord modifiers.
  let chordModifiers: string[] = [];
  if (config.chordGrouping && rawModifiers.length > 0) {
    // Exclude Caps Lock from shortcut chords so normal uppercase typing stays clean.
    const cleaned = normalizeModifierList(rawModifiers).filter(
      (mod) => getModifierFamily(mod) !== "caps",
    );

    // When `showModifiers` is off, still preserve true shortcut chords
    // (Command/Control/Alt/Option/Super/Fn) while dropping bare Shift on
    // printable characters so normal capitalized text stays clean.
    const isShiftOnly =
      cleaned.length === 1 && getModifierFamily(cleaned[0]) === "shift";
    if (config.showModifiers || !isShiftOnly) {
      chordModifiers = cleaned;
    }
  }

  // If this press forms a grouped chord, upgrade any immediately preceding
  // standalone modifier keycaps that belong to this chord so `⌘` + `C` becomes
  // one clean `⌘C` pill instead of `⌘` `⌘C`.
  let base = [...current];
  if (chordModifiers.length > 0) {
    const chordFamilies = new Set(
      chordModifiers
        .map((m) => getModifierFamily(m))
        .filter((f): f is NonNullable<typeof f> => f !== null),
    );
    const poppedFamilies = new Set<string>();
    while (base.length > 0) {
      const tail = base[base.length - 1];
      if (
        !tail ||
        tail.modifiers.length > 0 ||
        tail.count !== 1 ||
        now - tail.timestamp > CHORD_UPGRADE_WINDOW_MS
      ) {
        break;
      }
      const family = getModifierFamily(tail.raw);
      if (!family || !chordFamilies.has(family) || poppedFamilies.has(family)) {
        break;
      }
      poppedFamilies.add(family);
      base.pop();
    }
  }

  const latest = base[base.length - 1];
  if (
    config.collapseRepeats &&
    latest &&
    latest.raw === raw &&
    sameModifiers(latest.modifiers, chordModifiers) &&
    now - latest.timestamp <= REPEAT_COLLAPSE_WINDOW_MS
  ) {
    const updated: Keystroke = {
      ...latest,
      count: latest.count + 1,
      pulse: latest.pulse + 1,
      timestamp: now,
    };
    return {
      keys: [...base.slice(0, -1), updated].slice(-max),
      changed: true,
    };
  }

  return {
    keys: [
      ...base,
      {
        id: allocId(),
        raw,
        modifiers: chordModifiers,
        count: 1,
        pulse: 0,
        timestamp: now,
      },
    ].slice(-max),
    changed: true,
  };
}

/**
 * Computes the remaining auto-hide delay in milliseconds, or `null` when
 * auto-hide is disabled or the buffer is empty. Returns `0` when already expired.
 */
export function computeRemainingAutoHideMs(
  keys: readonly Keystroke[],
  autoHideMs: number,
  now: number,
): number | null {
  if (autoHideMs <= 0 || keys.length === 0) {
    return null;
  }
  const latest = keys[keys.length - 1];
  if (!latest) {
    return null;
  }
  return Math.max(0, autoHideMs - (now - latest.timestamp));
}

/**
 * Filters standalone modifier keycaps out of the live buffer when
 * `showModifiers` is toggled off while keeping grouped shortcut chords intact.
 */
export function filterVisibleModifiers(
  keys: readonly Keystroke[],
  showModifiers: boolean,
): Keystroke[] {
  if (showModifiers) {
    return [...keys];
  }
  return keys.filter((k) => k.modifiers.length > 0 || !isModifierRawKey(k.raw));
}

/**
 * Connects to the Rust keystroke listener (`start_keystroke_stream`) and
 * maintains a reactive rolling buffer with modifier filtering, chord grouping,
 * repeat collapsing, inactivity auto-hide, secure-input awareness, and clean
 * channel reconnection.
 */
export function useKeystrokeStream(
  options: UseKeystrokeStreamOptions,
): UseKeystrokeStreamReturn {
  const keys = ref<Keystroke[]>([]);
  const status = ref<StreamStatus>("starting");
  const error = ref<string | null>(null);
  const secureInputActive = ref(false);

  let nextKeyId = 0;
  let connectionToken = 0;
  let disposed = false;
  let autoHideTimer: ReturnType<typeof setTimeout> | null = null;
  let unlistenRetry: UnlistenFn | undefined;
  let unlistenSecureInput: UnlistenFn | undefined;

  function cancelAutoHide(): void {
    if (autoHideTimer !== null) {
      clearTimeout(autoHideTimer);
      autoHideTimer = null;
    }
  }

  function scheduleAutoHide(overrideDelayMs?: number): void {
    cancelAutoHide();
    if (disposed || keys.value.length === 0) {
      return;
    }
    const configuredDelay = toValue(options.autoHideMs);
    if (configuredDelay <= 0) {
      return;
    }
    const delay = overrideDelayMs ?? configuredDelay;
    if (delay <= 0) {
      keys.value = [];
      return;
    }
    autoHideTimer = setTimeout(() => {
      autoHideTimer = null;
      if (!disposed) {
        keys.value = [];
      }
    }, delay);
  }

  function handleStreamEvent(rawEvent: RawStreamEvent): void {
    const parsed = parseStreamEvent(rawEvent);
    if (!parsed) {
      return;
    }

    if (parsed.kind === "error") {
      cancelAutoHide();
      status.value = "error";
      error.value = parsed.message;
      return;
    }

    status.value = "listening";
    error.value = null;

    const result = reduceKeystrokeBuffer(
      keys.value,
      parsed.key,
      parsed.modifiers,
      {
        maxKeys: toValue(options.maxKeys),
        collapseRepeats: toValue(options.collapseRepeats),
        showModifiers: toValue(options.showModifiers),
        chordGrouping: options.chordGrouping ? toValue(options.chordGrouping) : true,
      },
      Date.now(),
      () => nextKeyId++,
    );

    if (result.changed) {
      keys.value = result.keys;
      scheduleAutoHide();
    }
  }

  async function connect(): Promise<void> {
    if (disposed) {
      return;
    }
    const token = ++connectionToken;
    status.value = "starting";
    error.value = null;

    const channel = new Channel<RawStreamEvent>();
    channel.onmessage = (event) => {
      if (disposed || token !== connectionToken) {
        return;
      }
      handleStreamEvent(event);
    };

    try {
      await invoke("start_keystroke_stream", { channel });
      if (disposed || token !== connectionToken) {
        return;
      }
      if (status.value === "starting") {
        status.value = "listening";
      }
    } catch (cause) {
      if (disposed || token !== connectionToken) {
        return;
      }
      cancelAutoHide();
      const message = cause instanceof Error ? cause.message : String(cause);
      status.value = "error";
      error.value = `Could not start listener: ${message}`;
    }
  }

  function clear(): void {
    cancelAutoHide();
    keys.value = [];
  }

  async function retry(): Promise<void> {
    cancelAutoHide();
    await connect();
  }

  // Showing fewer keys drops the oldest immediately.
  watch(
    () => toValue(options.maxKeys),
    (max) => {
      const safeMax = Math.max(1, max);
      if (keys.value.length > safeMax) {
        keys.value = keys.value.slice(-safeMax);
      }
    },
  );

  // Hiding modifiers removes standalone modifier keycaps immediately while
  // keeping grouped shortcut chords intact.
  watch(
    () => toValue(options.showModifiers),
    (show) => {
      if (!show && keys.value.length > 0) {
        const filtered = filterVisibleModifiers(keys.value, show);
        if (filtered.length !== keys.value.length) {
          keys.value = filtered;
          if (filtered.length === 0) {
            cancelAutoHide();
          }
        }
      }
    },
  );

  // React cleanly when the auto-hide duration changes while keys are visible.
  watch(
    () => toValue(options.autoHideMs),
    (delay) => {
      const remaining = computeRemainingAutoHideMs(keys.value, delay, Date.now());
      if (remaining === null) {
        cancelAutoHide();
        return;
      }
      scheduleAutoHide(remaining);
    },
  );

  onMounted(async () => {
    void connect();

    try {
      const active = await invoke<boolean>("get_secure_input_state");
      if (!disposed) {
        secureInputActive.value = Boolean(active);
      }
    } catch {
      // Safe fallback outside Tauri or on backends without secure-input queries.
    }

    try {
      const stopRetry = await listen("keystroke:retry-requested", () => {
        if (!disposed) {
          void retry();
        }
      });
      if (disposed) {
        stopRetry();
      } else {
        unlistenRetry = stopRetry;
      }
    } catch {
      // Ignore outside Tauri runtime.
    }

    try {
      const stopSecure = await listen<{ active: boolean }>(
        "keystroke:secure-input",
        (event) => {
          if (disposed) {
            return;
          }
          const active = Boolean(event.payload?.active);
          secureInputActive.value = active;
          if (active) {
            clear();
          }
        },
      );
      if (disposed) {
        stopSecure();
      } else {
        unlistenSecureInput = stopSecure;
      }
    } catch {
      // Ignore outside Tauri runtime.
    }
  });

  onBeforeUnmount(() => {
    disposed = true;
    connectionToken += 1;
    cancelAutoHide();
    unlistenRetry?.();
    unlistenSecureInput?.();
  });

  return { keys, status, error, secureInputActive, clear, retry };
}
