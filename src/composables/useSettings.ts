import { onBeforeUnmount, onMounted, ref, type Ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  DEFAULT_DARK_THEME_ID,
  DEFAULT_LIGHT_THEME_ID,
} from "../themes/registry";

export type HudSize = "compact" | "medium" | "large";

export type HudPositionPreset =
  | "bottom-center"
  | "bottom-left"
  | "bottom-right"
  | "top-center"
  | "top-left"
  | "top-right";

export type KeyLabelStyle = "auto" | "symbols" | "text";

export type PlatformName = "macos" | "windows" | "linux";

export type SettingsTab = "themes" | "hud" | "general" | "about";

export type PermissionTarget = "input-monitoring" | "accessibility";

export interface PermissionStatus {
  inputMonitoring: boolean;
  accessibility: boolean;
  platform: PlatformName | "unknown";
  supported?: boolean;
  waylandSession?: boolean;
  accessibilityRequired?: boolean;
}

export interface ShortcutStatus {
  pauseRegistered: boolean;
  hudRegistered: boolean;
  error?: string | null;
}

/** Mirrors `Settings` in `src-tauri/src/settings.rs`. */
export interface Settings {
  windowVisible: boolean;
  paused: boolean;
  showOnStartup: boolean;
  keyCount: number;
  hudSize: HudSize;
  hudOpacity: number;
  hudPosition: HudPositionPreset;
  clickThrough: boolean;
  autoHideMs: number;
  collapseRepeats: boolean;
  showModifiers: boolean;
  keyLabelStyle: KeyLabelStyle;
  uppercaseLetters: boolean;
  chordGrouping: boolean;
  globalShortcutsEnabled: boolean;
  shortcutTogglePause: string;
  shortcutToggleHud: string;
  themeId: string;
  syncThemeWithSystem: boolean;
  lightThemeId: string;
  darkThemeId: string;
}

export type SettingsPatch = Partial<Settings>;

export const DEFAULT_KEY_COUNT = 5;
export const DEFAULT_SHORTCUT_TOGGLE_PAUSE = "CommandOrControl+Alt+Shift+P";
export const DEFAULT_SHORTCUT_TOGGLE_HUD = "CommandOrControl+Alt+Shift+H";

export const DEFAULT_SETTINGS: Readonly<Settings> = {
  windowVisible: true,
  paused: false,
  showOnStartup: true,
  keyCount: DEFAULT_KEY_COUNT,
  hudSize: "medium",
  hudOpacity: 1.0,
  hudPosition: "bottom-center",
  clickThrough: false,
  autoHideMs: 0,
  collapseRepeats: true,
  showModifiers: true,
  keyLabelStyle: "auto",
  uppercaseLetters: true,
  chordGrouping: true,
  globalShortcutsEnabled: true,
  shortcutTogglePause: DEFAULT_SHORTCUT_TOGGLE_PAUSE,
  shortcutToggleHud: DEFAULT_SHORTCUT_TOGGLE_HUD,
  themeId: DEFAULT_DARK_THEME_ID,
  syncThemeWithSystem: true,
  lightThemeId: DEFAULT_LIGHT_THEME_ID,
  darkThemeId: DEFAULT_DARK_THEME_ID,
};

export const HUD_SIZE_OPTIONS = [
  { value: "compact", label: "Compact" },
  { value: "medium", label: "Medium" },
  { value: "large", label: "Large" },
] as const satisfies readonly { value: HudSize; label: string }[];

export const AUTO_HIDE_OPTIONS = [
  { value: 0, label: "Never" },
  { value: 1500, label: "1.5 seconds" },
  { value: 3000, label: "3 seconds" },
  { value: 5000, label: "5 seconds" },
  { value: 10000, label: "10 seconds" },
] as const satisfies readonly { value: number; label: string }[];

/**
 * Commands that read or mutate settings, window state, shortcuts, and OS
 * permissions. Rust applies changes and broadcasts `settings-changed` to every
 * window.
 */
export const settingsCommands = {
  getSettings: () => invoke<Settings>("get_settings"),
  updateSettings: (patch: SettingsPatch) =>
    invoke<Settings>("update_settings", { patch }),
  resetWindowPosition: () => invoke<Settings>("reset_window_position"),
  resetSettings: () => invoke<Settings>("reset_settings"),
  openSettingsWindow: (tab?: SettingsTab) =>
    invoke<void>("open_settings_window", tab ? { tab } : {}),
  relaunchApp: () => invoke<void>("relaunch_app"),
  retryKeystrokeStream: () => invoke<void>("retry_keystroke_stream"),
  getSecureInputState: () => invoke<boolean>("get_secure_input_state"),
  getShortcutStatus: () => invoke<ShortcutStatus>("get_shortcut_status"),
  openExternalUrl: (url: string) => invoke<void>("open_external_url", { url }),
  checkPermissions: () => invoke<PermissionStatus>("check_permissions"),
  requestPermissions: () => invoke<PermissionStatus>("request_permissions"),
  openPermissionSettings: (target: PermissionTarget) =>
    invoke<void>("open_permission_settings", { target }),
};

export type CoalescedResult<T> =
  | { status: "ok"; value: T }
  | { status: "superseded" }
  | { status: "error"; error: unknown };

interface QueuedEntry {
  run: () => Promise<unknown>;
  resolve: (result: CoalescedResult<unknown>) => void;
}

export interface KeyedCoalescer {
  enqueue: <T>(
    key: string,
    operation: () => Promise<T>,
  ) => Promise<CoalescedResult<T>>;
  isPending: (key: string) => boolean;
}

/**
 * Latest-wins per-key async coalescer.
 *
 * Ensures rapid mutations to the same setting (e.g. holding arrow keys on a
 * slider or rapidly clicking theme cards) serialize cleanly without dropping
 * the final value or snapping controls back to stale state.
 */
export function createKeyedCoalescer(
  onPendingChange?: (key: string, active: boolean) => void,
): KeyedCoalescer {
  const inFlight = new Set<string>();
  const queued = new Map<string, QueuedEntry>();

  function setBusy(key: string, active: boolean): void {
    if (active) {
      inFlight.add(key);
    } else {
      inFlight.delete(key);
    }
    onPendingChange?.(key, active);
  }

  async function drain(key: string, initial: QueuedEntry): Promise<void> {
    setBusy(key, true);
    let current: QueuedEntry | undefined = initial;

    try {
      while (current) {
        const entry = current;
        try {
          const value = await entry.run();
          entry.resolve({ status: "ok", value });
        } catch (error) {
          entry.resolve({ status: "error", error });
        }

        const next = queued.get(key);
        if (next) {
          queued.delete(key);
          current = next;
        } else {
          current = undefined;
        }
      }
    } finally {
      setBusy(key, false);
    }
  }

  function enqueue<T>(
    key: string,
    operation: () => Promise<T>,
  ): Promise<CoalescedResult<T>> {
    return new Promise<CoalescedResult<T>>((resolve) => {
      const entry: QueuedEntry = {
        run: operation,
        resolve: resolve as (result: CoalescedResult<unknown>) => void,
      };

      if (inFlight.has(key)) {
        const previous = queued.get(key);
        if (previous) {
          previous.resolve({ status: "superseded" });
        }
        queued.set(key, entry);
        return;
      }

      void drain(key, entry);
    });
  }

  return {
    enqueue,
    isPending: (key: string) => inFlight.has(key) || queued.has(key),
  };
}

// Shared per-window reactive store so multiple composables (`useSettings` +
// `useTheme`) share a single IPC subscription and error state.
const sharedSettings = ref<Settings | null>(null);
const sharedError = ref<string | null>(null);
const sharedLoading = ref(false);

let subscriberCount = 0;
let unlistenFn: UnlistenFn | undefined;
let initToken = 0;

function formatError(cause: unknown): string {
  return cause instanceof Error ? cause.message : String(cause);
}

function normalizeSettings(raw: Partial<Settings>): Settings {
  return {
    ...DEFAULT_SETTINGS,
    ...raw,
  };
}

async function fetchInitialSettings(token: number): Promise<void> {
  sharedLoading.value = true;
  try {
    const initial = normalizeSettings(await settingsCommands.getSettings());
    if (token !== initToken) {
      return;
    }
    // Keep a newer broadcast if one arrived while loading.
    sharedSettings.value ??= initial;
    sharedError.value = null;
  } catch (cause) {
    if (token !== initToken) {
      return;
    }
    sharedError.value = `Could not load settings: ${formatError(cause)}`;
    console.error("Could not load settings:", cause);
  } finally {
    if (token === initToken) {
      sharedLoading.value = false;
    }
  }
}

async function startSharedListener(): Promise<void> {
  const token = ++initToken;

  try {
    const stop = await listen<Partial<Settings>>("settings-changed", (event) => {
      sharedSettings.value = normalizeSettings(event.payload);
      sharedError.value = null;
    });
    if (token !== initToken || subscriberCount <= 0) {
      stop();
      return;
    }
    unlistenFn = stop;
  } catch (cause) {
    if (token !== initToken) {
      return;
    }
    sharedError.value = `Could not subscribe to settings updates: ${formatError(cause)}`;
    console.error("Could not subscribe to settings updates:", cause);
  }

  await fetchInitialSettings(token);
}

function stopSharedListener(): void {
  initToken += 1;
  unlistenFn?.();
  unlistenFn = undefined;
}

export async function refreshSettings(): Promise<void> {
  sharedLoading.value = true;
  try {
    const latest = normalizeSettings(await settingsCommands.getSettings());
    sharedSettings.value = latest;
    sharedError.value = null;
  } catch (cause) {
    sharedError.value = `Could not reload settings: ${formatError(cause)}`;
    console.error("Could not reload settings:", cause);
  } finally {
    sharedLoading.value = false;
  }
}

function registerSettingsConsumer(): void {
  onMounted(() => {
    subscriberCount += 1;
    if (subscriberCount === 1) {
      void startSharedListener();
    }
  });

  onBeforeUnmount(() => {
    subscriberCount = Math.max(0, subscriberCount - 1);
    if (subscriberCount === 0) {
      stopSharedListener();
    }
  });
}

export interface UseSettingsStateReturn {
  settings: Ref<Settings | null>;
  error: Ref<string | null>;
  loading: Ref<boolean>;
  refresh: () => Promise<void>;
}

/**
 * Full settings state including reactive `error`, `loading`, and `refresh`.
 */
export function useSettingsState(): UseSettingsStateReturn {
  registerSettingsConsumer();
  return {
    settings: sharedSettings,
    error: sharedError,
    loading: sharedLoading,
    refresh: refreshSettings,
  };
}

/**
 * Live settings, kept in sync with changes made from any window or the menu
 * bar icon. `null` until the first value arrives.
 */
export function useSettings(): Ref<Settings | null> {
  registerSettingsConsumer();
  return sharedSettings;
}
