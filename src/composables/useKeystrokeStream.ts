import { onMounted, ref, toValue, watch, type MaybeRefOrGetter } from "vue";
import { Channel, invoke } from "@tauri-apps/api/core";

type StreamEvent =
  | { kind: "key"; data: string }
  | { kind: "error"; data: string };

export interface KeyEntry {
  id: number;
  label: string;
}

export type StreamStatus = "starting" | "listening" | "error";

/**
 * Connects to the Rust keystroke listener and keeps a rolling buffer of the
 * `maxKeys` most recent keys. The OS listener lives for the lifetime of the
 * process, so there is nothing to tear down here.
 */
export function useKeystrokeStream(maxKeys: MaybeRefOrGetter<number>) {
  const keys = ref<KeyEntry[]>([]);
  const status = ref<StreamStatus>("starting");
  const error = ref<string | null>(null);

  let nextKeyId = 0;

  const channel = new Channel<StreamEvent>();
  channel.onmessage = (event) => {
    if (event.kind === "key") {
      status.value = "listening";
      error.value = null;
      keys.value = [
        ...keys.value,
        { id: nextKeyId++, label: event.data },
      ].slice(-toValue(maxKeys));
    } else {
      status.value = "error";
      error.value = event.data;
    }
  };

  async function start() {
    try {
      await invoke("start_keystroke_stream", { channel });
      if (status.value === "starting") {
        status.value = "listening";
      }
    } catch (cause) {
      const message = cause instanceof Error ? cause.message : String(cause);
      status.value = "error";
      error.value = `Could not start listener: ${message}`;
    }
  }

  function clear() {
    keys.value = [];
  }

  // Showing fewer keys drops the oldest right away.
  watch(
    () => toValue(maxKeys),
    (max) => {
      keys.value = keys.value.slice(-max);
    },
  );

  onMounted(start);

  return { keys, status, error, clear };
}
