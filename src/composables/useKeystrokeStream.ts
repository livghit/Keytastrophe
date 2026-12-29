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
import { isModifierRawKey } from "../keycaps";

type StreamEvent =
  | { kind: "key"; data: string }
  | { kind: "error"; data: string };

export interface Keystroke {
  id: number;
  raw: string;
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
}

export interface UseKeystrokeStreamReturn {
  keys: Ref<Keystroke[]>;
  status: Ref<StreamStatus>;
  error: Ref<string | null>;
  clear: () => void;
  retry: () => Promise<void>;
}

export const REPEAT_COLLAPSE_WINDOW_MS = 2000;

/**
 * Connects to the Rust keystroke listener (`start_keystroke_stream`) and
 * maintains a reactive rolling buffer with modifier filtering, repeat
 * collapsing, inactivity auto-hide, and clean channel reconnection.
 */
export function useKeystrokeStream(
  options: UseKeystrokeStreamOptions,
): UseKeystrokeStreamReturn {
  const keys = ref<Keystroke[]>([]);
  const status = ref<StreamStatus>("starting");
  const error = ref<string | null>(null);

  let nextKeyId = 0;
  let connectionToken = 0;
  let disposed = false;
  let autoHideTimer: ReturnType<typeof setTimeout> | null = null;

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

  function handleStreamEvent(event: StreamEvent): void {
    if (event.kind === "error") {
      cancelAutoHide();
      status.value = "error";
      error.value = event.data;
      return;
    }

    status.value = "listening";
    error.value = null;

    const raw = event.data;
    if (!raw) {
      return;
    }

    if (!toValue(options.showModifiers) && isModifierRawKey(raw)) {
      return;
    }

    const now = Date.now();
    const max = Math.max(1, toValue(options.maxKeys));
    const latest = keys.value[keys.value.length - 1];

    if (
      toValue(options.collapseRepeats) &&
      latest &&
      latest.raw === raw &&
      now - latest.timestamp <= REPEAT_COLLAPSE_WINDOW_MS
    ) {
      const updated: Keystroke = {
        ...latest,
        count: latest.count + 1,
        pulse: latest.pulse + 1,
        timestamp: now,
      };
      keys.value = [...keys.value.slice(0, -1), updated].slice(-max);
    } else {
      keys.value = [
        ...keys.value,
        {
          id: nextKeyId++,
          raw,
          count: 1,
          pulse: 0,
          timestamp: now,
        },
      ].slice(-max);
    }

    scheduleAutoHide();
  }

  async function connect(): Promise<void> {
    if (disposed) {
      return;
    }
    const token = ++connectionToken;
    status.value = "starting";
    error.value = null;

    const channel = new Channel<StreamEvent>();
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

  // Hiding modifiers removes any currently displayed modifier keycaps right away.
  watch(
    () => toValue(options.showModifiers),
    (show) => {
      if (!show && keys.value.length > 0) {
        const filtered = keys.value.filter((k) => !isModifierRawKey(k.raw));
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
      if (delay <= 0) {
        cancelAutoHide();
        return;
      }
      const latest = keys.value[keys.value.length - 1];
      if (!latest) {
        cancelAutoHide();
        return;
      }
      const remaining = delay - (Date.now() - latest.timestamp);
      scheduleAutoHide(remaining);
    },
  );

  onMounted(() => {
    void connect();
  });

  onBeforeUnmount(() => {
    disposed = true;
    connectionToken += 1;
    cancelAutoHide();
  });

  return { keys, status, error, clear, retry };
}
