import { onBeforeUnmount, onMounted, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

/** Mirrors `Settings` in `src-tauri/src/settings.rs`. */
export interface Settings {
  keyCount: number;
  windowVisible: boolean;
  paused: boolean;
}

export const DEFAULT_KEY_COUNT = 5;
export const KEY_COUNT_OPTIONS = [3, 4, 5, 6, 7, 8, 9, 10];

/**
 * Commands that change a setting. Rust applies the change and broadcasts the
 * new settings to every window, so callers don't need the return value.
 */
export const settingsCommands = {
  setKeyCount: (count: number) => invoke<Settings>("set_key_count", { count }),
  setWindowVisible: (visible: boolean) =>
    invoke<Settings>("set_window_visible", { visible }),
  setPaused: (paused: boolean) => invoke<Settings>("set_paused", { paused }),
  resetWindowPosition: () => invoke<void>("reset_window_position"),
};

/**
 * Live settings, kept in sync with changes made from any window or the menu
 * bar icon. `null` until the first value arrives.
 */
export function useSettings() {
  const settings = ref<Settings | null>(null);

  let unlisten: UnlistenFn | undefined;
  let disposed = false;

  onMounted(async () => {
    try {
      const stop = await listen<Settings>("settings-changed", (event) => {
        settings.value = event.payload;
      });
      if (disposed) {
        stop();
        return;
      }
      unlisten = stop;

      const initial = await invoke<Settings>("get_settings");
      // A change broadcast while this was loading is newer; keep it.
      settings.value ??= initial;
    } catch (cause) {
      console.error("Could not load settings:", cause);
    }
  });

  onBeforeUnmount(() => {
    disposed = true;
    unlisten?.();
  });

  return settings;
}
