import { onBeforeUnmount, onMounted, ref, type Ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { HudSurfaceMode } from "../themes/schema";
import {
  DEFAULT_DARK_THEME_ID,
  DEFAULT_LIGHT_THEME_ID,
} from "../themes/registry";

export type { HudSurfaceMode };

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

export type PermissionTarget = "input-monitoring" | "accessibility";

export interface PermissionStatus {
  inputMonitoring: boolean;
  accessibility: boolean;
  platform: PlatformName;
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
  themeId: string;
  syncThemeWithSystem: boolean;
  lightThemeId: string;
  darkThemeId: string;
}

export type SettingsPatch = Partial<Settings>;

export interface HudSizeMetrics {
  keycap: number;
  gap: number;
  padX: number;
  hideSlot: number;
  height: number;
}

/** Must match `hud_dimensions()` in `src-tauri/src/windows.rs`. */
export const HUD_SIZE_METRICS: Readonly<Record<HudSize, HudSizeMetrics>> = {
  compact: { keycap: 40, gap: 6, padX: 12, hideSlot: 32, height: 64 },
  medium: { keycap: 48, gap: 8, padX: 14, hideSlot: 36, height: 76 },
  large: { keycap: 58, gap: 10, padX: 16, hideSlot: 40, height: 92 },
};

export const DEFAULT_KEY_COUNT = 5;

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
  themeId: DEFAULT_DARK_THEME_ID,
  syncThemeWithSystem: true,
  lightThemeId: DEFAULT_LIGHT_THEME_ID,
  darkThemeId: DEFAULT_DARK_THEME_ID,
};

export const KEY_COUNT_OPTIONS = [3, 4, 5, 6, 7, 8, 9, 10] as const;

export const HUD_SIZE_OPTIONS = [
  { value: "compact", label: "Compact" },
  { value: "medium", label: "Medium" },
  { value: "large", label: "Large" },
] as const satisfies readonly { value: HudSize; label: string }[];

export const HUD_POSITION_OPTIONS = [
  { value: "bottom-center", label: "Bottom Center" },
  { value: "bottom-left", label: "Bottom Left" },
  { value: "bottom-right", label: "Bottom Right" },
  { value: "top-center", label: "Top Center" },
  { value: "top-left", label: "Top Left" },
  { value: "top-right", label: "Top Right" },
] as const satisfies readonly { value: HudPositionPreset; label: string }[];

export const AUTO_HIDE_OPTIONS = [
  { value: 0, label: "Never" },
  { value: 1500, label: "1.5 seconds" },
  { value: 3000, label: "3 seconds" },
  { value: 5000, label: "5 seconds" },
  { value: 10000, label: "10 seconds" },
] as const satisfies readonly { value: number; label: string }[];

export const KEY_LABEL_STYLE_OPTIONS = [
  { value: "auto", label: "Automatic" },
  { value: "symbols", label: "Symbols (⌘ ⇧ ⌥)" },
  { value: "text", label: "Text (Cmd Shift Alt)" },
] as const satisfies readonly { value: KeyLabelStyle; label: string }[];

/**
 * Commands that read or mutate settings, window state, and OS permissions.
 * Rust applies changes and broadcasts `settings-changed` to every window.
 */
export const settingsCommands = {
  getSettings: () => invoke<Settings>("get_settings"),
  updateSettings: (patch: SettingsPatch) =>
    invoke<Settings>("update_settings", { patch }),
  resetWindowPosition: () => invoke<Settings>("reset_window_position"),
  resetSettings: () => invoke<Settings>("reset_settings"),
  openSettingsWindow: () => invoke<void>("open_settings_window"),
  setHudSurfaceMode: (surfaceMode: HudSurfaceMode, radius?: number) =>
    invoke<void>("set_hud_surface_mode", {
      surfaceMode,
      ...(radius !== undefined ? { radius } : {}),
    }),
  checkPermissions: () => invoke<PermissionStatus>("check_permissions"),
  requestPermissions: () => invoke<PermissionStatus>("request_permissions"),
  openPermissionSettings: (target: PermissionTarget) =>
    invoke<void>("open_permission_settings", { target }),

  // Compatibility helpers delegating to `update_settings`.
  setKeyCount: (count: number) =>
    invoke<Settings>("update_settings", { patch: { keyCount: count } }),
  setWindowVisible: (visible: boolean) =>
    invoke<Settings>("update_settings", { patch: { windowVisible: visible } }),
  setPaused: (paused: boolean) =>
    invoke<Settings>("update_settings", { patch: { paused } }),
};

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

async function fetchInitialSettings(token: number): Promise<void> {
  sharedLoading.value = true;
  try {
    const initial = await settingsCommands.getSettings();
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
    const stop = await listen<Settings>("settings-changed", (event) => {
      sharedSettings.value = event.payload;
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
    const latest = await settingsCommands.getSettings();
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

/** Reactive settings error ref shared across the window. */
export function useSettingsError(): Ref<string | null> {
  return sharedError;
}

/**
 * Live settings, kept in sync with changes made from any window or the menu
 * bar icon. `null` until the first value arrives.
 */
export function useSettings(): Ref<Settings | null> {
  registerSettingsConsumer();
  return sharedSettings;
}
