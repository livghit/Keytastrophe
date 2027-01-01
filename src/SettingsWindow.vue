<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { getVersion } from "@tauri-apps/api/app";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { disable, enable, isEnabled } from "@tauri-apps/plugin-autostart";
import packageMeta from "../package.json";
import {
  AUTO_HIDE_OPTIONS,
  DEFAULT_SETTINGS,
  DEFAULT_SHORTCUT_TOGGLE_HUD,
  DEFAULT_SHORTCUT_TOGGLE_PAUSE,
  HUD_SIZE_OPTIONS,
  createKeyedCoalescer,
  settingsCommands,
  useSettingsState,
  type HudPositionPreset,
  type HudSize,
  type KeyLabelStyle,
  type PermissionStatus,
  type PermissionTarget,
  type PlatformName,
  type Settings,
  type SettingsPatch,
  type SettingsTab,
  type ShortcutStatus,
} from "./composables/useSettings";
import { useTheme } from "./composables/useTheme";
import type {
  ThemeAppearance,
  ThemeDefinition,
  ThemeEntry,
} from "./themes/schema";
import ThemeEditorModal from "./components/ThemeEditorModal.vue";
import ThemeGallery from "./components/ThemeGallery.vue";
import ThemePreview from "./components/ThemePreview.vue";
import AppButton from "./components/ui/AppButton.vue";
import AppSegmented, {
  type SegmentedOption,
} from "./components/ui/AppSegmented.vue";
import AppSelect from "./components/ui/AppSelect.vue";
import AppSlider from "./components/ui/AppSlider.vue";
import AppSwitch from "./components/ui/AppSwitch.vue";

const GITHUB_REPO_URL = "https://github.com/livghit/Keytastrophe";
const GITHUB_RELEASES_URL = `${GITHUB_REPO_URL}/releases`;
const GITHUB_ISSUES_URL = `${GITHUB_REPO_URL}/issues`;
const GITHUB_LICENSE_URL = `${GITHUB_REPO_URL}/blob/master/LICENSE`;

const VALID_TABS: readonly SettingsTab[] = ["themes", "hud", "general", "about"];

function parseSettingsTab(raw: unknown): SettingsTab | null {
  if (typeof raw !== "string") {
    return null;
  }
  const normalized = raw.trim().toLowerCase() as SettingsTab;
  return VALID_TABS.includes(normalized) ? normalized : null;
}

function readInitialTab(): SettingsTab {
  if (typeof window !== "undefined") {
    const param = new URLSearchParams(window.location.search).get("tab");
    const parsed = parseSettingsTab(param);
    if (parsed) {
      return parsed;
    }
  }
  return "themes";
}

const NAV_TABS: readonly { id: SettingsTab; label: string }[] = [
  { id: "themes", label: "Themes" },
  { id: "hud", label: "HUD" },
  { id: "general", label: "General & Capture" },
  { id: "about", label: "About" },
];

const LABEL_STYLE_SEGMENTS: readonly SegmentedOption<KeyLabelStyle>[] = [
  { value: "auto", label: "Auto" },
  { value: "symbols", label: "Symbols" },
  { value: "text", label: "Text" },
];

const POSITION_GRID: readonly {
  value: HudPositionPreset;
  label: string;
}[] = [
  { value: "top-left", label: "Top Left" },
  { value: "top-center", label: "Top Center" },
  { value: "top-right", label: "Top Right" },
  { value: "bottom-left", label: "Bottom Left" },
  { value: "bottom-center", label: "Bottom Center" },
  { value: "bottom-right", label: "Bottom Right" },
];

const {
  settings,
  error: settingsError,
  loading: settingsLoading,
  refresh: refreshSettings,
} = useSettingsState();

const {
  allThemes,
  builtinThemes,
  customThemeErrors,
  themesDir,
  activeTheme,
  resolvedActiveTheme,
  systemAppearance,
  refreshCustomThemes,
  saveCustomTheme,
  deleteCustomTheme,
  openThemesFolder,
  importThemeJson,
  exportThemeJson,
} = useTheme({ settings, syncNativeSurface: false });

const appVersion = ref<string>(packageMeta.version || "1.0.0");
const activeTab = ref<SettingsTab>(readInitialTab());
const tabButtonRefs = ref<HTMLButtonElement[]>([]);
const positionButtonRefs = ref<HTMLButtonElement[]>([]);
const permissionsSectionRef = ref<HTMLElement | null>(null);
const actionError = ref<string | null>(null);
const dismissSettingsError = ref(false);
const pendingKeys = ref<Set<string>>(new Set());

function setPending(key: string, active: boolean) {
  const next = new Set(pendingKeys.value);
  if (active) {
    next.add(key);
  } else {
    next.delete(key);
  }
  pendingKeys.value = next;
}

function isPending(key: string): boolean {
  return pendingKeys.value.has(key);
}

// Latest-wins per-key async coalescer so rapid slider arrow keys and fast
// theme card clicks never drop mutations or snap controls backward.
const coalescer = createKeyedCoalescer(setPending);

// Launch at login
const launchAtLogin = ref(false);
const launchAtLoginReady = ref(false);
const launchAtLoginError = ref<string | null>(null);

// Platform & OS permissions
function readInitialPlatform(): PlatformName {
  if (typeof document !== "undefined") {
    const attr = document.documentElement.dataset.platform;
    if (attr === "macos" || attr === "windows" || attr === "linux") {
      return attr;
    }
  }
  return "macos";
}

const platform = ref<PlatformName>(readInitialPlatform());
const permissions = ref<PermissionStatus | null>(null);
const permissionsLoading = ref(false);
const permissionsError = ref<string | null>(null);
const retryCaptureNotice = ref<string | null>(null);
let retryCaptureTimer: ReturnType<typeof setTimeout> | undefined;
let previousInputMonitoring: boolean | null = null;

// Global shortcuts status & interactive recorder
const shortcutStatus = ref<ShortcutStatus | null>(null);
const shortcutStatusLoaded = ref(false);
const shortcutStatusError = ref<string | null>(null);
const recordingShortcut = ref<"pause" | "hud" | null>(null);

// Opposite-polarity temporary preview override (from ThemeGallery)
const previewOverrideTheme = ref<ThemeEntry | null>(null);

// Smooth live slider drafts (update ThemePreview at 60fps; commit on release)
const draftKeyCount = ref<number>(DEFAULT_SETTINGS.keyCount);
const draftHudOpacity = ref<number>(DEFAULT_SETTINGS.hudOpacity);

// Reset confirmation & inline status
const confirmingReset = ref(false);
const resetPositionDone = ref(false);
let resetPositionTimer: ReturnType<typeof setTimeout> | undefined;

// Theme editor modal state
const editorOpen = ref(false);
const editorMode = ref<"create" | "edit" | "duplicate">("create");
const editorInitialTheme = ref<ThemeDefinition | null>(null);

let unlistenNavigate: UnlistenFn | undefined;
let unlistenShortcuts: UnlistenFn | undefined;

const currentSettings = computed<Settings>(
  () => settings.value ?? DEFAULT_SETTINGS,
);
const controlsDisabled = computed(() => !settings.value);
const traySurfaceName = computed(() =>
  platform.value === "macos" ? "menu bar" : "system tray",
);

const showPermissionWarningBanner = computed(
  () =>
    platform.value === "macos" &&
    permissions.value !== null &&
    !permissions.value.inputMonitoring,
);

const accessibilityIsRequired = computed(
  () => permissions.value?.accessibilityRequired === true,
);

const visibleBannerError = computed(() => {
  if (actionError.value) {
    return actionError.value;
  }
  if (!dismissSettingsError.value && settingsError.value) {
    return settingsError.value;
  }
  return null;
});

const initialLoadFailed = computed(
  () =>
    !settings.value && !settingsLoading.value && Boolean(settingsError.value),
);

const existingThemeIds = computed(() =>
  allThemes.value.map((entry) => entry.definition.id),
);

const displayedPreviewTheme = computed(
  () => previewOverrideTheme.value?.resolved ?? resolvedActiveTheme.value,
);

const previewNoticeLabel = computed(() =>
  previewOverrideTheme.value
    ? `Previewing ${previewOverrideTheme.value.definition.name}`
    : null,
);

const keyLabelPreviewHint = computed(() => {
  const style = currentSettings.value.keyLabelStyle;
  if (style === "symbols") {
    return "Always renders Mac-style glyphs (⌘ ⇧ ⌥ ↩ ⌫).";
  }
  if (style === "text") {
    return platform.value === "macos"
      ? "Always renders readable text labels (Cmd Shift Opt Enter Bksp)."
      : "Always renders readable text labels (Ctrl Shift Alt Enter Bksp).";
  }
  return platform.value === "macos"
    ? "Uses symbols on macOS (⌘ ⇧ ⌥) and native text labels on Windows & Linux."
    : "Uses native text labels on this OS and symbols on macOS.";
});

const themeCredits = computed(() => {
  const grouped = new Map<string, { label: string; author: string }>();
  for (const entry of builtinThemes.value) {
    const author = entry.definition.author?.trim();
    if (!author || author.toLowerCase() === "keytastrophe") {
      continue;
    }
    const label = entry.definition.family?.trim() || entry.definition.name;
    const key = `${label.toLowerCase()}::${author.toLowerCase()}`;
    if (!grouped.has(key)) {
      grouped.set(key, { label, author });
    }
  }
  return Array.from(grouped.values()).sort((a, b) =>
    a.label.localeCompare(b.label),
  );
});

watch(activeTab, () => {
  recordingShortcut.value = null;
});

watch(
  settings,
  (next) => {
    if (!next) {
      return;
    }
    if (!isPending("keyCount")) {
      draftKeyCount.value = next.keyCount;
    }
    if (!isPending("hudOpacity")) {
      draftHudOpacity.value = next.hudOpacity;
    }
    dismissSettingsError.value = false;
  },
  { immediate: true },
);

watch(settingsError, (err) => {
  if (err) {
    dismissSettingsError.value = false;
  }
});

function formatCause(cause: unknown): string {
  return cause instanceof Error ? cause.message : String(cause);
}

async function runCoalesced<T>(
  key: string,
  operation: () => Promise<T>,
  failurePrefix: string,
): Promise<"ok" | "superseded" | "error"> {
  const result = await coalescer.enqueue(key, operation);
  if (result.status === "ok") {
    actionError.value = null;
    return "ok";
  }
  if (result.status === "superseded") {
    return "superseded";
  }
  actionError.value = `${failurePrefix}: ${formatCause(result.error)}`;
  console.error(failurePrefix, result.error);
  return "error";
}

async function patchSettings(
  key: string,
  patch: SettingsPatch,
  failurePrefix: string,
): Promise<"ok" | "superseded" | "error"> {
  if (!settings.value) {
    return "error";
  }
  return runCoalesced(
    key,
    () => settingsCommands.updateSettings(patch),
    failurePrefix,
  );
}

function onDismissError() {
  if (actionError.value) {
    actionError.value = null;
  } else {
    dismissSettingsError.value = true;
  }
}

async function onRetryLoad() {
  actionError.value = null;
  dismissSettingsError.value = false;
  await refreshSettings();
}

function setTabButtonRef(el: unknown, index: number) {
  if (el instanceof HTMLButtonElement) {
    tabButtonRefs.value[index] = el;
  }
}

function onTabKeydown(event: KeyboardEvent, index: number) {
  let nextIndex = index;
  if (event.key === "ArrowRight") {
    nextIndex = (index + 1) % NAV_TABS.length;
  } else if (event.key === "ArrowLeft") {
    nextIndex = (index - 1 + NAV_TABS.length) % NAV_TABS.length;
  } else if (event.key === "Home") {
    nextIndex = 0;
  } else if (event.key === "End") {
    nextIndex = NAV_TABS.length - 1;
  } else {
    return;
  }
  event.preventDefault();
  const nextTab = NAV_TABS[nextIndex];
  if (nextTab) {
    activeTab.value = nextTab.id;
    tabButtonRefs.value[nextIndex]?.focus();
  }
}

function setPositionButtonRef(el: unknown, index: number) {
  if (el instanceof HTMLButtonElement) {
    positionButtonRefs.value[index] = el;
  }
}

function onPositionKeydown(event: KeyboardEvent, index: number) {
  if (controlsDisabled.value) {
    return;
  }

  const total = POSITION_GRID.length;
  const cols = 3;
  let nextIndex = index;

  if (event.key === "ArrowRight") {
    nextIndex = (index + 1) % total;
  } else if (event.key === "ArrowLeft") {
    nextIndex = (index - 1 + total) % total;
  } else if (event.key === "ArrowDown") {
    nextIndex = (index + cols) % total;
  } else if (event.key === "ArrowUp") {
    nextIndex = (index - cols + total) % total;
  } else if (event.key === "Home") {
    nextIndex = 0;
  } else if (event.key === "End") {
    nextIndex = total - 1;
  } else {
    return;
  }

  event.preventDefault();
  const nextPreset = POSITION_GRID[nextIndex];
  if (!nextPreset) {
    return;
  }
  positionButtonRefs.value[nextIndex]?.focus();
  if (nextPreset.value !== currentSettings.value.hudPosition) {
    onSelectPosition(nextPreset.value);
  }
}

function jumpToPermissions() {
  activeTab.value = "general";
  void nextTick(() => {
    permissionsSectionRef.value?.scrollIntoView({
      behavior: "smooth",
      block: "center",
    });
  });
}

// ── Theme actions ────────────────────────────────────────────────────────

function onToggleSyncWithSystem(value: boolean) {
  if (!value) {
    previewOverrideTheme.value = null;
  }
  void patchSettings(
    "syncThemeWithSystem",
    { syncThemeWithSystem: value },
    "Could not update system appearance sync",
  );
}

function onSelectTheme(entry: ThemeEntry) {
  const id = entry.definition.id;
  if (currentSettings.value.syncThemeWithSystem) {
    const patch: SettingsPatch =
      entry.definition.appearance === "light"
        ? { lightThemeId: id }
        : { darkThemeId: id };
    void patchSettings("theme", patch, "Could not assign theme");
    return;
  }
  previewOverrideTheme.value = null;
  void patchSettings("theme", { themeId: id }, "Could not switch theme");
}

function onAssignThemeSlot(slot: ThemeAppearance, id: string) {
  const patch: SettingsPatch =
    slot === "light" ? { lightThemeId: id } : { darkThemeId: id };
  void patchSettings(`slot-${slot}`, patch, `Could not update ${slot} theme`);
}

function onPreviewThemeOverride(entry: ThemeEntry | null) {
  previewOverrideTheme.value = entry;
}

function onSwitchToManualTheme(entry: ThemeEntry) {
  previewOverrideTheme.value = null;
  void patchSettings(
    "theme",
    { syncThemeWithSystem: false, themeId: entry.definition.id },
    "Could not switch to manual theme",
  );
}

function openCreateThemeModal() {
  editorMode.value = "create";
  editorInitialTheme.value = null;
  editorOpen.value = true;
}

function openDuplicateThemeModal(entry: ThemeEntry) {
  editorMode.value = "duplicate";
  editorInitialTheme.value = entry.definition;
  editorOpen.value = true;
}

function openEditThemeModal(entry: ThemeEntry) {
  editorMode.value = "edit";
  editorInitialTheme.value = entry.definition;
  editorOpen.value = true;
}

async function onEditorSaved(payload: { entry: ThemeEntry; apply: boolean }) {
  editorOpen.value = false;
  if (!payload.apply || !settings.value) {
    return;
  }

  previewOverrideTheme.value = null;
  const { id, appearance } = payload.entry.definition;
  if (!currentSettings.value.syncThemeWithSystem) {
    await patchSettings("theme", { themeId: id }, "Could not apply saved theme");
    return;
  }

  if (appearance === systemAppearance.value) {
    const patch: SettingsPatch =
      appearance === "light" ? { lightThemeId: id } : { darkThemeId: id };
    await patchSettings("theme", patch, "Could not apply saved theme");
  } else {
    await patchSettings(
      "theme",
      { syncThemeWithSystem: false, themeId: id },
      "Could not apply saved theme",
    );
  }
}

// ── HUD actions ──────────────────────────────────────────────────────────

function onToggleShowHud(value: boolean) {
  void patchSettings(
    "windowVisible",
    { windowVisible: value },
    "Could not update HUD visibility",
  );
}

function onToggleClickThrough(value: boolean) {
  void patchSettings(
    "clickThrough",
    { clickThrough: value },
    "Could not update HUD lock state",
  );
}

function onChangeHudSize(value: HudSize) {
  void patchSettings(
    "hudSize",
    { hudSize: value },
    "Could not change HUD size",
  );
}

function onCommitKeyCount(value: number) {
  const clamped = Math.max(3, Math.min(10, Math.round(value)));
  draftKeyCount.value = clamped;
  void patchSettings(
    "keyCount",
    { keyCount: clamped },
    "Could not change key count",
  ).then((status) => {
    if (status === "error" && settings.value && !isPending("keyCount")) {
      draftKeyCount.value = settings.value.keyCount;
    }
  });
}

function onCommitHudOpacity(value: number) {
  const normalized = Math.max(0.4, Math.min(1, Number(value.toFixed(2))));
  draftHudOpacity.value = normalized;
  void patchSettings(
    "hudOpacity",
    { hudOpacity: normalized },
    "Could not change HUD opacity",
  ).then((status) => {
    if (status === "error" && settings.value && !isPending("hudOpacity")) {
      draftHudOpacity.value = settings.value.hudOpacity;
    }
  });
}

function onChangeAutoHide(value: number) {
  void patchSettings(
    "autoHideMs",
    { autoHideMs: value },
    "Could not update auto-clear timer",
  );
}

function onSelectPosition(preset: HudPositionPreset) {
  void patchSettings(
    "hudPosition",
    { hudPosition: preset },
    "Could not update HUD position",
  );
}

function onResetPosition() {
  void runCoalesced(
    "resetPosition",
    async () => {
      await settingsCommands.resetWindowPosition();
      resetPositionDone.value = true;
      clearTimeout(resetPositionTimer);
      resetPositionTimer = setTimeout(() => {
        resetPositionDone.value = false;
      }, 1600);
    },
    "Could not reset HUD position",
  );
}

// ── General & Capture actions ────────────────────────────────────────────

function onTogglePaused(value: boolean) {
  void patchSettings(
    "paused",
    { paused: value },
    "Could not change capture pause state",
  );
}

function onToggleChordGrouping(value: boolean) {
  void patchSettings(
    "chordGrouping",
    { chordGrouping: value },
    "Could not update shortcut chord grouping",
  );
}

function onToggleUppercaseLetters(value: boolean) {
  void patchSettings(
    "uppercaseLetters",
    { uppercaseLetters: value },
    "Could not update uppercase keycap letters",
  );
}

function onToggleCollapseRepeats(value: boolean) {
  void patchSettings(
    "collapseRepeats",
    { collapseRepeats: value },
    "Could not update repeated-key collapsing",
  );
}

function onToggleShowModifiers(value: boolean) {
  void patchSettings(
    "showModifiers",
    { showModifiers: value },
    "Could not update modifier key visibility",
  );
}

function onChangeKeyLabelStyle(value: KeyLabelStyle) {
  void patchSettings(
    "keyLabelStyle",
    { keyLabelStyle: value },
    "Could not change key label style",
  );
}

function onToggleShowOnStartup(value: boolean) {
  void patchSettings(
    "showOnStartup",
    { showOnStartup: value },
    "Could not update startup visibility",
  );
}

function onToggleLaunchAtLogin(nextValue: boolean) {
  void runCoalesced(
    "launchAtLogin",
    async () => {
      await (nextValue ? enable() : disable());
      launchAtLogin.value = await isEnabled();
      launchAtLoginError.value = null;
    },
    "Could not update Launch at Login",
  );
}

// ── Global Shortcuts ─────────────────────────────────────────────────────

async function refreshShortcutStatus() {
  try {
    shortcutStatus.value = await settingsCommands.getShortcutStatus();
    shortcutStatusError.value = null;
  } catch (cause) {
    shortcutStatusError.value = formatCause(cause);
  } finally {
    shortcutStatusLoaded.value = true;
  }
}

function onToggleGlobalShortcuts(value: boolean) {
  void patchSettings(
    "globalShortcutsEnabled",
    { globalShortcutsEnabled: value },
    "Could not update global shortcuts",
  ).then((res) => {
    if (res === "ok") {
      void refreshShortcutStatus();
    }
  });
}

function updateShortcutValue(which: "pause" | "hud", value: string) {
  const key = which === "pause" ? "shortcutTogglePause" : "shortcutToggleHud";
  const patch: SettingsPatch =
    which === "pause"
      ? { shortcutTogglePause: value }
      : { shortcutToggleHud: value };

  void patchSettings(key, patch, "Could not update global shortcut").then(
    (res) => {
      if (res === "ok") {
        void refreshShortcutStatus();
      }
    },
  );
}

function formatShortcutDisplay(accelerator: string): string {
  const trimmed = accelerator.trim();
  if (!trimmed) {
    return "Not set";
  }
  const parts = trimmed.split("+").map((p) => p.trim()).filter(Boolean);
  if (platform.value === "macos") {
    return parts
      .map((part) => {
        switch (part.toLowerCase()) {
          case "commandorcontrol":
          case "cmdorctrl":
          case "command":
          case "cmd":
          case "super":
            return "⌘";
          case "shift":
            return "⇧";
          case "alt":
          case "option":
            return "⌥";
          case "control":
          case "ctrl":
            return "⌃";
          default:
            return part.toUpperCase();
        }
      })
      .join("");
  }

  return parts
    .map((part) => {
      switch (part.toLowerCase()) {
        case "commandorcontrol":
        case "cmdorctrl":
          return "Ctrl";
        case "control":
        case "ctrl":
          return "Ctrl";
        case "alt":
        case "option":
          return "Alt";
        case "shift":
          return "Shift";
        case "super":
        case "command":
        case "cmd":
          return platform.value === "windows" ? "Win" : "Super";
        default:
          return part.length === 1 ? part.toUpperCase() : part;
      }
    })
    .join("+");
}

function keyEventToAccelerator(event: KeyboardEvent): string | null {
  const ignoredKeys = new Set([
    "Shift",
    "Control",
    "Alt",
    "Meta",
    "OS",
    "CapsLock",
    "Fn",
  ]);
  if (ignoredKeys.has(event.key)) {
    return null;
  }

  const mods: string[] = [];
  if (platform.value === "macos") {
    if (event.metaKey) {
      mods.push("CommandOrControl");
    }
    if (event.ctrlKey) {
      mods.push("Control");
    }
  } else {
    if (event.ctrlKey) {
      mods.push("CommandOrControl");
    }
    if (event.metaKey) {
      mods.push("Super");
    }
  }
  if (event.altKey) {
    mods.push("Alt");
  }
  if (event.shiftKey) {
    mods.push("Shift");
  }
  if (mods.length === 0) {
    return null;
  }

  let mainKey = "";
  if (/^Key[A-Z]$/.test(event.code)) {
    mainKey = event.code.slice(3);
  } else if (/^Digit[0-9]$/.test(event.code)) {
    mainKey = event.code.slice(5);
  } else if (/^F([1-9]|1[0-9]|20)$/.test(event.code)) {
    mainKey = event.code;
  } else if (event.code === "Space") {
    mainKey = "Space";
  } else if (event.key.length === 1 && /[a-z0-9]/i.test(event.key)) {
    mainKey = event.key.toUpperCase();
  } else {
    return null;
  }

  return [...mods, mainKey].join("+");
}

function toggleShortcutRecording(which: "pause" | "hud") {
  recordingShortcut.value = recordingShortcut.value === which ? null : which;
}

function onRecorderKeydown(event: KeyboardEvent) {
  if (!recordingShortcut.value) {
    return;
  }
  event.preventDefault();
  event.stopPropagation();

  if (event.key === "Escape") {
    recordingShortcut.value = null;
    return;
  }

  if (
    (event.key === "Backspace" || event.key === "Delete") &&
    !event.metaKey &&
    !event.ctrlKey &&
    !event.altKey &&
    !event.shiftKey
  ) {
    const target = recordingShortcut.value;
    recordingShortcut.value = null;
    updateShortcutValue(target, "");
    return;
  }

  const accel = keyEventToAccelerator(event);
  if (accel) {
    const target = recordingShortcut.value;
    recordingShortcut.value = null;
    updateShortcutValue(target, accel);
  }
}

// ── Permissions (macOS & Linux Wayland) ──────────────────────────────────

function normalizePlatform(raw: PermissionStatus["platform"]): PlatformName {
  if (raw === "macos" || raw === "windows" || raw === "linux") {
    return raw;
  }
  return platform.value;
}

async function refreshPermissions() {
  if (permissionsLoading.value) {
    return;
  }
  permissionsLoading.value = true;
  permissionsError.value = null;
  try {
    const status = await settingsCommands.checkPermissions();
    const wasMissing = previousInputMonitoring === false;
    permissions.value = status;
    platform.value = normalizePlatform(status.platform);
    previousInputMonitoring = status.inputMonitoring;

    if (wasMissing && status.inputMonitoring) {
      void settingsCommands.retryKeystrokeStream().catch(() => {});
    }
  } catch (cause) {
    permissionsError.value = formatCause(cause);
    console.error("Could not check OS permissions:", cause);
  } finally {
    permissionsLoading.value = false;
  }
}

function onRequestPermissions() {
  void runCoalesced(
    "requestPermissions",
    async () => {
      const status = await settingsCommands.requestPermissions();
      const wasMissing = previousInputMonitoring === false;
      permissions.value = status;
      permissionsError.value = null;
      platform.value = normalizePlatform(status.platform);
      previousInputMonitoring = status.inputMonitoring;
      if (wasMissing && status.inputMonitoring) {
        await settingsCommands.retryKeystrokeStream().catch(() => {});
      }
    },
    "Could not request macOS permissions",
  );
}

function onOpenPermissionSettings(target: PermissionTarget) {
  void runCoalesced(
    `openPerm-${target}`,
    () => settingsCommands.openPermissionSettings(target),
    "Could not open System Settings",
  );
}

function onRetryCaptureFromSettings() {
  void runCoalesced(
    "retryCapture",
    async () => {
      await settingsCommands.retryKeystrokeStream();
      retryCaptureNotice.value =
        "Reconnecting capture stream… If macOS still blocks input, click Restart Keytastrophe.";
      clearTimeout(retryCaptureTimer);
      retryCaptureTimer = setTimeout(() => {
        retryCaptureNotice.value = null;
      }, 4500);
    },
    "Could not retry keystroke capture",
  );
}

function onRelaunchApp() {
  void runCoalesced(
    "relaunchApp",
    () => settingsCommands.relaunchApp(),
    "Could not restart Keytastrophe",
  );
}

// ── About actions ────────────────────────────────────────────────────────

function onOpenExternalLink(url: string) {
  void runCoalesced(
    `openUrl-${url}`,
    async () => {
      try {
        await settingsCommands.openExternalUrl(url);
      } catch (cause) {
        if (!("__TAURI_INTERNALS__" in window)) {
          window.open(url, "_blank", "noopener,noreferrer");
          return;
        }
        throw cause;
      }
    },
    "Could not open external link",
  );
}

function onOpenThemesFolderFromAbout() {
  void runCoalesced(
    "openThemesFolder",
    () => openThemesFolder(),
    "Could not open themes folder",
  );
}

function onConfirmResetAllSettings() {
  void runCoalesced(
    "resetAllSettings",
    async () => {
      await settingsCommands.resetSettings();
      previewOverrideTheme.value = null;
      confirmingReset.value = false;
      void refreshShortcutStatus();
    },
    "Could not reset settings",
  );
}

function onWindowFocus() {
  if (platform.value === "macos") {
    void refreshPermissions();
  }
}

onMounted(async () => {
  window.addEventListener("focus", onWindowFocus);
  window.addEventListener("keydown", onRecorderKeydown, true);

  // Load dynamic app version from Tauri bundle metadata.
  try {
    const version = await getVersion();
    if (version) {
      appVersion.value = version;
    }
  } catch {
    // Keep package.json version fallback in browser mode.
  }

  // Subscribe to tab navigation requests from HUD / tray.
  try {
    unlistenNavigate = await listen<{ tab?: string }>(
      "settings:navigate",
      (event) => {
        const next = parseSettingsTab(event.payload?.tab);
        if (next) {
          activeTab.value = next;
          if (next === "general") {
            void refreshPermissions();
          }
        }
      },
    );
  } catch {
    // Safe fallback outside Tauri.
  }

  // Subscribe to live global shortcut registration status updates.
  try {
    unlistenShortcuts = await listen<ShortcutStatus>(
      "shortcuts-status-changed",
      (event) => {
        shortcutStatus.value = event.payload;
        shortcutStatusError.value = null;
        shortcutStatusLoaded.value = true;
      },
    );
  } catch {
    // Safe fallback outside Tauri.
  }

  // Load Launch at Login status independently so failures don't block Settings.
  try {
    launchAtLogin.value = await isEnabled();
    launchAtLoginReady.value = true;
    launchAtLoginError.value = null;
  } catch (cause) {
    launchAtLoginReady.value = false;
    launchAtLoginError.value = formatCause(cause);
    console.error("Could not check login item status:", cause);
  }

  await Promise.all([refreshPermissions(), refreshShortcutStatus()]);
});

onBeforeUnmount(() => {
  window.removeEventListener("focus", onWindowFocus);
  window.removeEventListener("keydown", onRecorderKeydown, true);
  unlistenNavigate?.();
  unlistenShortcuts?.();
  clearTimeout(resetPositionTimer);
  clearTimeout(retryCaptureTimer);
});
</script>

<template>
  <div class="settings-shell">
    <!-- Sticky Header & Tab Bar -->
    <header class="settings-header">
      <div class="brand">
        <img
          src="/keytastrophe-mark.png"
          alt=""
          class="brand-logo"
          width="24"
          height="24"
        />
        <span class="brand-name">Keytastrophe</span>
      </div>

      <nav class="tab-nav" role="tablist" aria-label="Settings sections">
        <button
          v-for="(tab, index) in NAV_TABS"
          :id="`tab-${tab.id}`"
          :key="tab.id"
          :ref="(el) => setTabButtonRef(el, index)"
          type="button"
          role="tab"
          class="tab-btn"
          :class="{ 'is-active': activeTab === tab.id }"
          :aria-selected="activeTab === tab.id"
          :aria-controls="`panel-${tab.id}`"
          :tabindex="activeTab === tab.id ? 0 : -1"
          @click="activeTab = tab.id"
          @keydown="onTabKeydown($event, index)"
        >
          {{ tab.label }}
        </button>
      </nav>
    </header>

    <!-- Main Scrollable Viewport -->
    <main class="settings-main">
      <!-- Top-level macOS Input Monitoring warning across all tabs -->
      <div
        v-if="showPermissionWarningBanner"
        class="permission-banner"
        role="alert"
      >
        <div class="permission-banner-copy">
          <span class="permission-dot" aria-hidden="true">!</span>
          <div>
            <strong>macOS Input Monitoring permission is required</strong>
            <span>
              Grant access in Privacy & Security, then restart Keytastrophe to
              capture keystrokes globally.
            </span>
          </div>
        </div>
        <div class="permission-banner-actions">
          <AppButton
            size="sm"
            variant="primary"
            @click="jumpToPermissions"
          >
            Fix Permissions
          </AppButton>
          <AppButton
            size="sm"
            variant="secondary"
            :loading="isPending('requestPermissions')"
            @click="onRequestPermissions"
          >
            Request Access
          </AppButton>
        </div>
      </div>

      <!-- Dismissible Error Banner -->
      <div
        v-if="visibleBannerError"
        class="error-banner"
        role="alert"
      >
        <div class="error-banner-copy">
          <span class="error-dot" aria-hidden="true">!</span>
          <span>{{ visibleBannerError }}</span>
        </div>
        <div class="error-banner-actions">
          <AppButton
            v-if="initialLoadFailed"
            size="sm"
            variant="secondary"
            :loading="settingsLoading"
            @click="onRetryLoad"
          >
            Retry
          </AppButton>
          <button
            type="button"
            class="error-dismiss"
            aria-label="Dismiss error"
            @click="onDismissError"
          >
            ×
          </button>
        </div>
      </div>

      <!-- Subtle loading banner while initial IPC settings arrive -->
      <div
        v-else-if="!settings && settingsLoading"
        class="loading-strip"
        role="status"
      >
        Loading preferences…
      </div>

      <!-- ── Tab 1: Themes ─────────────────────────────────────────── -->
      <section
        v-show="activeTab === 'themes'"
        id="panel-themes"
        role="tabpanel"
        aria-labelledby="tab-themes"
        class="tab-panel"
      >
        <ThemePreview
          :theme="displayedPreviewTheme"
          :hud-size="currentSettings.hudSize"
          :hud-opacity="draftHudOpacity"
          :key-count="draftKeyCount"
          :key-label-style="currentSettings.keyLabelStyle"
          :collapse-repeats="currentSettings.collapseRepeats"
          :show-modifiers="currentSettings.showModifiers"
          :uppercase-letters="currentSettings.uppercaseLetters"
          :chord-grouping="currentSettings.chordGrouping"
          :platform="platform"
          :preview-notice="previewNoticeLabel"
          @clear-preview="previewOverrideTheme = null"
        />

        <ThemeGallery
          :all-themes="allThemes"
          :custom-theme-errors="customThemeErrors"
          :active-theme-id="activeTheme.definition.id"
          :sync-theme-with-system="currentSettings.syncThemeWithSystem"
          :system-appearance="systemAppearance"
          :light-theme-id="currentSettings.lightThemeId"
          :dark-theme-id="currentSettings.darkThemeId"
          :theme-id="currentSettings.themeId"
          :preview-override-id="previewOverrideTheme?.definition.id ?? null"
          :disabled="controlsDisabled"
          :sync-busy="isPending('syncThemeWithSystem')"
          :import-theme-json="importThemeJson"
          :delete-custom-theme="deleteCustomTheme"
          :open-themes-folder="openThemesFolder"
          :refresh-custom-themes="refreshCustomThemes"
          :export-theme-json="exportThemeJson"
          @toggle-sync="onToggleSyncWithSystem"
          @select-theme="onSelectTheme"
          @assign-slot="onAssignThemeSlot"
          @preview-theme="onPreviewThemeOverride"
          @switch-to-manual-theme="onSwitchToManualTheme"
          @create-theme="openCreateThemeModal"
          @duplicate-theme="openDuplicateThemeModal"
          @edit-theme="openEditThemeModal"
        />
      </section>

      <!-- ── Tab 2: HUD ────────────────────────────────────────────── -->
      <section
        v-show="activeTab === 'hud'"
        id="panel-hud"
        role="tabpanel"
        aria-labelledby="tab-hud"
        class="tab-panel"
      >
        <ThemePreview
          :theme="resolvedActiveTheme"
          :hud-size="currentSettings.hudSize"
          :hud-opacity="draftHudOpacity"
          :key-count="draftKeyCount"
          :key-label-style="currentSettings.keyLabelStyle"
          :collapse-repeats="currentSettings.collapseRepeats"
          :show-modifiers="currentSettings.showModifiers"
          :uppercase-letters="currentSettings.uppercaseLetters"
          :chord-grouping="currentSettings.chordGrouping"
          :platform="platform"
          compact
        />

        <div class="settings-section">
          <h2 class="section-heading">Visibility & Interaction</h2>
          <div class="settings-group">
            <div class="row">
              <div class="row-copy">
                <label for="hud-show" class="row-title">Show HUD</label>
                <span class="row-detail">
                  Display the floating keystroke bar on screen.
                </span>
              </div>
              <AppSwitch
                id="hud-show"
                :model-value="currentSettings.windowVisible"
                :disabled="controlsDisabled"
                :busy="isPending('windowVisible')"
                @update:model-value="onToggleShowHud"
              />
            </div>

            <div class="row">
              <div class="row-copy">
                <label for="hud-click-through" class="row-title">
                  Lock HUD (Click-Through)
                </label>
                <span id="hud-lock-detail" class="row-detail">
                  Mouse clicks pass straight through the HUD. Unlock anytime
                  from the {{ traySurfaceName }} or right here.
                </span>
              </div>
              <AppSwitch
                id="hud-click-through"
                :model-value="currentSettings.clickThrough"
                :disabled="controlsDisabled"
                :busy="isPending('clickThrough')"
                aria-describedby="hud-lock-detail"
                @update:model-value="onToggleClickThrough"
              />
            </div>
          </div>
        </div>

        <div class="settings-section">
          <h2 class="section-heading">Layout & Opacity</h2>
          <div class="settings-group">
            <div class="row">
              <div class="row-copy">
                <span class="row-title">HUD Size</span>
                <span class="row-detail">
                  Adjusts keycap dimensions and bar height.
                </span>
              </div>
              <AppSegmented
                :model-value="currentSettings.hudSize"
                :options="HUD_SIZE_OPTIONS"
                label="HUD size"
                size="sm"
                :disabled="controlsDisabled"
                @update:model-value="onChangeHudSize"
              />
            </div>

            <div class="row">
              <div class="row-copy">
                <label for="hud-key-count" class="row-title">Keys Shown</label>
                <span class="row-detail">
                  Number of recent keycaps kept visible (3 to 10).
                </span>
              </div>
              <AppSlider
                id="hud-key-count"
                v-model="draftKeyCount"
                :min="3"
                :max="10"
                :step="1"
                :disabled="controlsDisabled"
                :format-value="(val) => `${val} keys`"
                readout-width="58px"
                label="Keys shown"
                @commit="onCommitKeyCount"
              />
            </div>

            <div class="row">
              <div class="row-copy">
                <label for="hud-opacity" class="row-title">HUD Opacity</label>
                <span class="row-detail">
                  Overall translucency of the floating bar (40% to 100%).
                </span>
              </div>
              <AppSlider
                id="hud-opacity"
                v-model="draftHudOpacity"
                :min="0.4"
                :max="1"
                :step="0.01"
                :disabled="controlsDisabled"
                :format-value="(val) => `${Math.round(val * 100)}%`"
                readout-width="52px"
                label="HUD opacity"
                @commit="onCommitHudOpacity"
              />
            </div>

            <div class="row">
              <div class="row-copy">
                <label for="hud-auto-hide" class="row-title">
                  Auto-Clear Inactivity
                </label>
                <span class="row-detail">
                  Clears displayed keycaps after typing pauses.
                </span>
              </div>
              <AppSelect
                id="hud-auto-hide"
                :model-value="currentSettings.autoHideMs"
                :options="AUTO_HIDE_OPTIONS"
                :disabled="controlsDisabled"
                label="Auto-clear inactivity duration"
                @update:model-value="onChangeAutoHide"
              />
            </div>
          </div>
        </div>

        <div class="settings-section">
          <div class="section-heading-row">
            <h2 class="section-heading">Screen Anchor</h2>
            <AppButton
              size="sm"
              variant="secondary"
              :disabled="controlsDisabled"
              :loading="isPending('resetPosition')"
              @click="onResetPosition"
            >
              {{ resetPositionDone ? "Position Reset" : "Reset Position" }}
            </AppButton>
          </div>

          <div class="anchor-card">
            <div class="anchor-copy">
              <p class="anchor-title">Default placement preset</p>
              <p class="anchor-detail">
                Choose where the HUD snaps on your monitor. You can also drag
                the unlocked HUD anywhere on screen and reset back to this
                anchor at any time.
              </p>
            </div>

            <div
              class="monitor-frame"
              role="radiogroup"
              aria-label="HUD screen anchor position"
            >
              <div class="monitor-grid">
                <button
                  v-for="(pos, index) in POSITION_GRID"
                  :key="pos.value"
                  :ref="(el) => setPositionButtonRef(el, index)"
                  type="button"
                  role="radio"
                  class="anchor-cell"
                  :class="[
                    `anchor-cell--${pos.value}`,
                    { 'is-active': currentSettings.hudPosition === pos.value },
                  ]"
                  :aria-checked="currentSettings.hudPosition === pos.value"
                  :aria-label="pos.label"
                  :title="pos.label"
                  :tabindex="currentSettings.hudPosition === pos.value ? 0 : -1"
                  :disabled="controlsDisabled"
                  @click="onSelectPosition(pos.value)"
                  @keydown="onPositionKeydown($event, index)"
                >
                  <span class="anchor-pill" aria-hidden="true" />
                  <span class="anchor-cell-label">{{ pos.label }}</span>
                </button>
              </div>
            </div>
          </div>
        </div>
      </section>

      <!-- ── Tab 3: General & Capture ──────────────────────────────── -->
      <section
        v-show="activeTab === 'general'"
        id="panel-general"
        role="tabpanel"
        aria-labelledby="tab-general"
        class="tab-panel"
      >
        <!-- Linux Wayland notice -->
        <div
          v-if="permissions?.waylandSession"
          class="wayland-card"
          role="status"
        >
          <strong>Wayland session detected</strong>
          <p>
            Keytastrophe listens to global keystrokes over X11/XWayland. Native
            Wayland applications may not report keystrokes until Wayland global
            input capture is supported.
          </p>
        </div>

        <div class="settings-section">
          <h2 class="section-heading">Keystroke Capture</h2>
          <div class="settings-group">
            <div class="row">
              <div class="row-copy">
                <label for="general-pause" class="row-title">
                  Pause Capture
                </label>
                <span id="general-pause-detail" class="row-detail">
                  Stops listening and clears the HUD immediately. Use before
                  typing passwords or secrets.
                </span>
              </div>
              <AppSwitch
                id="general-pause"
                :model-value="currentSettings.paused"
                :disabled="controlsDisabled"
                :busy="isPending('paused')"
                aria-describedby="general-pause-detail"
                @update:model-value="onTogglePaused"
              />
            </div>

            <div class="row">
              <div class="row-copy">
                <label for="general-chords" class="row-title">
                  Group Shortcut Chords
                </label>
                <span class="row-detail">
                  Combine held modifiers and keys into one shortcut pill (e.g.
                  {{ platform === "macos" ? "⌘C, ⌘⇧K" : "Ctrl+C, Ctrl+Shift+K" }}).
                </span>
              </div>
              <AppSwitch
                id="general-chords"
                :model-value="currentSettings.chordGrouping"
                :disabled="controlsDisabled"
                :busy="isPending('chordGrouping')"
                @update:model-value="onToggleChordGrouping"
              />
            </div>

            <div class="row">
              <div class="row-copy">
                <label for="general-uppercase" class="row-title">
                  Uppercase Letter Keycaps
                </label>
                <span class="row-detail">
                  Display single-letter keycaps in uppercase (A–Z) like physical
                  keys.
                </span>
              </div>
              <AppSwitch
                id="general-uppercase"
                :model-value="currentSettings.uppercaseLetters"
                :disabled="controlsDisabled"
                :busy="isPending('uppercaseLetters')"
                @update:model-value="onToggleUppercaseLetters"
              />
            </div>

            <div class="row">
              <div class="row-copy">
                <label for="general-collapse" class="row-title">
                  Collapse Repeated Keys (×N)
                </label>
                <span class="row-detail">
                  Groups consecutive presses of the same key into a single
                  keycap with a repeat badge.
                </span>
              </div>
              <AppSwitch
                id="general-collapse"
                :model-value="currentSettings.collapseRepeats"
                :disabled="controlsDisabled"
                :busy="isPending('collapseRepeats')"
                @update:model-value="onToggleCollapseRepeats"
              />
            </div>

            <div class="row">
              <div class="row-copy">
                <label for="general-modifiers" class="row-title">
                  Show Modifier Keys
                </label>
                <span class="row-detail">
                  Show standalone Shift, Command/Super, Control, and Option/Alt
                  taps in the HUD.
                </span>
              </div>
              <AppSwitch
                id="general-modifiers"
                :model-value="currentSettings.showModifiers"
                :disabled="controlsDisabled"
                :busy="isPending('showModifiers')"
                @update:model-value="onToggleShowModifiers"
              />
            </div>

            <div class="row">
              <div class="row-copy">
                <span class="row-title">Key Label Style</span>
                <span class="row-detail">{{ keyLabelPreviewHint }}</span>
              </div>
              <AppSegmented
                :model-value="currentSettings.keyLabelStyle"
                :options="LABEL_STYLE_SEGMENTS"
                label="Key label style"
                size="sm"
                :disabled="controlsDisabled"
                @update:model-value="onChangeKeyLabelStyle"
              />
            </div>
          </div>
        </div>

        <!-- Global Shortcuts Section -->
        <div class="settings-section">
          <h2 class="section-heading">Global Shortcuts</h2>
          <div class="settings-group">
            <div class="row">
              <div class="row-copy">
                <label for="general-global-shortcuts" class="row-title">
                  Enable Global Shortcuts
                </label>
                <span class="row-detail">
                  Pause capture or toggle the HUD from any app without reaching
                  for the {{ traySurfaceName }}.
                </span>
              </div>
              <AppSwitch
                id="general-global-shortcuts"
                :model-value="currentSettings.globalShortcutsEnabled"
                :disabled="controlsDisabled"
                :busy="isPending('globalShortcutsEnabled')"
                @update:model-value="onToggleGlobalShortcuts"
              />
            </div>

            <div class="row row--stackable">
              <div class="row-copy">
                <div class="perm-title-row">
                  <span class="row-title">Pause / Resume Capture</span>
                  <span
                    v-if="currentSettings.globalShortcutsEnabled && currentSettings.shortcutTogglePause"
                    class="perm-badge"
                    :class="
                      shortcutStatusError
                        ? 'is-error'
                        : !shortcutStatusLoaded && shortcutStatus === null
                          ? 'is-neutral'
                          : shortcutStatus?.pauseRegistered
                            ? 'is-granted'
                            : 'is-missing'
                    "
                  >
                    {{
                      shortcutStatusError
                        ? "Unavailable"
                        : !shortcutStatusLoaded && shortcutStatus === null
                          ? "Checking…"
                          : shortcutStatus?.pauseRegistered
                            ? "Active"
                            : "Unavailable"
                    }}
                  </span>
                </div>
                <span class="row-detail">
                  Click Record and press a modifier + key combo (Esc to cancel,
                  Backspace to clear).
                </span>
              </div>
              <div class="shortcut-controls">
                <button
                  type="button"
                  class="shortcut-recorder"
                  :class="{ 'is-recording': recordingShortcut === 'pause' }"
                  :disabled="
                    controlsDisabled || !currentSettings.globalShortcutsEnabled
                  "
                  @click="toggleShortcutRecording('pause')"
                >
                  {{
                    recordingShortcut === "pause"
                      ? "Press shortcut…"
                      : formatShortcutDisplay(currentSettings.shortcutTogglePause)
                  }}
                </button>
                <AppButton
                  size="sm"
                  variant="ghost"
                  :disabled="
                    controlsDisabled ||
                    !currentSettings.globalShortcutsEnabled ||
                    currentSettings.shortcutTogglePause === DEFAULT_SHORTCUT_TOGGLE_PAUSE
                  "
                  title="Reset to default shortcut"
                  @click="updateShortcutValue('pause', DEFAULT_SHORTCUT_TOGGLE_PAUSE)"
                >
                  Reset
                </AppButton>
                <AppButton
                  v-if="currentSettings.shortcutTogglePause"
                  size="sm"
                  variant="ghost"
                  :disabled="
                    controlsDisabled || !currentSettings.globalShortcutsEnabled
                  "
                  title="Disable this shortcut"
                  @click="updateShortcutValue('pause', '')"
                >
                  Clear
                </AppButton>
              </div>
            </div>

            <div class="row row--stackable">
              <div class="row-copy">
                <div class="perm-title-row">
                  <span class="row-title">Show / Hide HUD</span>
                  <span
                    v-if="currentSettings.globalShortcutsEnabled && currentSettings.shortcutToggleHud"
                    class="perm-badge"
                    :class="
                      shortcutStatusError
                        ? 'is-error'
                        : !shortcutStatusLoaded && shortcutStatus === null
                          ? 'is-neutral'
                          : shortcutStatus?.hudRegistered
                            ? 'is-granted'
                            : 'is-missing'
                    "
                  >
                    {{
                      shortcutStatusError
                        ? "Unavailable"
                        : !shortcutStatusLoaded && shortcutStatus === null
                          ? "Checking…"
                          : shortcutStatus?.hudRegistered
                            ? "Active"
                            : "Unavailable"
                    }}
                  </span>
                </div>
                <span class="row-detail">
                  Quickly hide or reveal the floating overlay during demos.
                </span>
              </div>
              <div class="shortcut-controls">
                <button
                  type="button"
                  class="shortcut-recorder"
                  :class="{ 'is-recording': recordingShortcut === 'hud' }"
                  :disabled="
                    controlsDisabled || !currentSettings.globalShortcutsEnabled
                  "
                  @click="toggleShortcutRecording('hud')"
                >
                  {{
                    recordingShortcut === "hud"
                      ? "Press shortcut…"
                      : formatShortcutDisplay(currentSettings.shortcutToggleHud)
                  }}
                </button>
                <AppButton
                  size="sm"
                  variant="ghost"
                  :disabled="
                    controlsDisabled ||
                    !currentSettings.globalShortcutsEnabled ||
                    currentSettings.shortcutToggleHud === DEFAULT_SHORTCUT_TOGGLE_HUD
                  "
                  title="Reset to default shortcut"
                  @click="updateShortcutValue('hud', DEFAULT_SHORTCUT_TOGGLE_HUD)"
                >
                  Reset
                </AppButton>
                <AppButton
                  v-if="currentSettings.shortcutToggleHud"
                  size="sm"
                  variant="ghost"
                  :disabled="
                    controlsDisabled || !currentSettings.globalShortcutsEnabled
                  "
                  title="Disable this shortcut"
                  @click="updateShortcutValue('hud', '')"
                >
                  Clear
                </AppButton>
              </div>
            </div>
          </div>

          <p
            v-if="shortcutStatus?.error"
            class="shortcut-warning"
            role="alert"
          >
            {{ shortcutStatus.error }}
          </p>
        </div>

        <div class="settings-section">
          <h2 class="section-heading">Startup</h2>
          <div class="settings-group">
            <div class="row">
              <div class="row-copy">
                <label for="general-startup-hud" class="row-title">
                  Show HUD on Startup
                </label>
                <span class="row-detail">
                  Automatically reveal the floating HUD when Keytastrophe opens.
                </span>
              </div>
              <AppSwitch
                id="general-startup-hud"
                :model-value="currentSettings.showOnStartup"
                :disabled="controlsDisabled"
                :busy="isPending('showOnStartup')"
                @update:model-value="onToggleShowOnStartup"
              />
            </div>

            <div class="row">
              <div class="row-copy">
                <label for="general-login" class="row-title">
                  Launch at Login
                </label>
                <span class="row-detail">
                  Start Keytastrophe automatically when you sign in.
                </span>
                <span v-if="launchAtLoginError" class="row-error">
                  Unavailable right now ({{ launchAtLoginError }})
                </span>
              </div>
              <AppSwitch
                id="general-login"
                :model-value="launchAtLogin"
                :disabled="!launchAtLoginReady"
                :busy="isPending('launchAtLogin')"
                @update:model-value="onToggleLaunchAtLogin"
              />
            </div>
          </div>
        </div>

        <!-- macOS Permissions Card -->
        <div
          v-if="platform === 'macos'"
          id="macos-permissions"
          ref="permissionsSectionRef"
          class="settings-section"
        >
          <div class="section-heading-row">
            <h2 class="section-heading">macOS Permissions</h2>
            <div class="section-heading-actions">
              <AppButton
                size="sm"
                variant="secondary"
                :loading="isPending('requestPermissions')"
                @click="onRequestPermissions"
              >
                Request Permissions
              </AppButton>
              <AppButton
                size="sm"
                variant="ghost"
                :loading="permissionsLoading"
                @click="refreshPermissions"
              >
                Refresh
              </AppButton>
            </div>
          </div>

          <div class="settings-group">
            <div class="row">
              <div class="row-copy">
                <div class="perm-title-row">
                  <span class="row-title">Input Monitoring</span>
                  <span
                    class="perm-badge"
                    :class="
                      permissionsError
                        ? 'is-error'
                        : permissions === null
                          ? 'is-neutral'
                          : permissions.inputMonitoring
                            ? 'is-granted'
                            : 'is-missing'
                    "
                  >
                    {{
                      permissionsError
                        ? "Unavailable"
                        : permissions === null
                          ? "Checking…"
                          : permissions.inputMonitoring
                            ? "Granted"
                            : "Required"
                    }}
                  </span>
                </div>
                <span class="row-detail">
                  Required to observe global keystrokes across apps. macOS
                  usually requires restarting the app after toggling this switch.
                </span>
              </div>
              <AppButton
                size="sm"
                variant="secondary"
                :loading="isPending('openPerm-input-monitoring')"
                @click="onOpenPermissionSettings('input-monitoring')"
              >
                Open Settings
              </AppButton>
            </div>

            <div class="row">
              <div class="row-copy">
                <div class="perm-title-row">
                  <span class="row-title">Accessibility</span>
                  <span
                    class="perm-badge"
                    :class="
                      permissionsError
                        ? 'is-error'
                        : permissions === null
                          ? 'is-neutral'
                          : permissions.accessibility
                            ? 'is-granted'
                            : accessibilityIsRequired
                              ? 'is-missing'
                              : 'is-neutral'
                    "
                  >
                    {{
                      permissionsError
                        ? "Unavailable"
                        : permissions === null
                          ? "Checking…"
                          : permissions.accessibility
                            ? "Granted"
                            : accessibilityIsRequired
                              ? "Required"
                              : "Optional"
                    }}
                  </span>
                </div>
                <span class="row-detail">
                  {{
                    accessibilityIsRequired
                      ? "Required alongside Input Monitoring for global keystroke capture."
                      : "Optional — listen-only keystroke capture only requires Input Monitoring."
                  }}
                </span>
              </div>
              <AppButton
                size="sm"
                variant="secondary"
                :loading="isPending('openPerm-accessibility')"
                @click="onOpenPermissionSettings('accessibility')"
              >
                Open Settings
              </AppButton>
            </div>

            <div class="row row--stackable">
              <div class="row-copy">
                <span class="row-title">After granting permission</span>
                <span class="row-detail">
                  Retry capture live or restart Keytastrophe so macOS picks up
                  the new privacy grant cleanly.
                </span>
                <span v-if="permissionsError" class="row-error">
                  Could not check status: {{ permissionsError }}
                </span>
                <span v-else-if="retryCaptureNotice" class="row-status">
                  {{ retryCaptureNotice }}
                </span>
              </div>
              <div class="perm-recovery-actions">
                <AppButton
                  size="sm"
                  variant="secondary"
                  :loading="isPending('retryCapture')"
                  @click="onRetryCaptureFromSettings"
                >
                  Retry Capture
                </AppButton>
                <AppButton
                  size="sm"
                  variant="primary"
                  :loading="isPending('relaunchApp')"
                  @click="onRelaunchApp"
                >
                  Restart Keytastrophe
                </AppButton>
              </div>
            </div>
          </div>
        </div>
      </section>

      <!-- ── Tab 4: About ──────────────────────────────────────────── -->
      <section
        v-show="activeTab === 'about'"
        id="panel-about"
        role="tabpanel"
        aria-labelledby="tab-about"
        class="tab-panel"
      >
        <div class="about-hero">
          <img
            src="/keytastrophe-mark.png"
            alt="Keytastrophe logo"
            class="about-logo"
            width="52"
            height="52"
          />
          <div class="about-copy">
            <div class="about-title-row">
              <h2 class="about-title">Keytastrophe</h2>
              <span class="version-pill">v{{ appVersion }}</span>
              <span class="license-pill">MIT License</span>
            </div>
            <p class="about-subtitle">
              A minimal, themeable global keystroke visualizer built for
              demos, streams, tutorials, and keyboard craft.
            </p>
          </div>
        </div>

        <div class="settings-section">
          <h2 class="section-heading">Open Source & Links</h2>
          <div class="links-grid">
            <AppButton
              size="sm"
              variant="secondary"
              @click="onOpenExternalLink(GITHUB_REPO_URL)"
            >
              GitHub Repository
            </AppButton>
            <AppButton
              size="sm"
              variant="secondary"
              @click="onOpenExternalLink(GITHUB_RELEASES_URL)"
            >
              Releases & Changelog
            </AppButton>
            <AppButton
              size="sm"
              variant="secondary"
              @click="onOpenExternalLink(GITHUB_ISSUES_URL)"
            >
              Report an Issue
            </AppButton>
            <AppButton
              size="sm"
              variant="secondary"
              @click="onOpenExternalLink(GITHUB_LICENSE_URL)"
            >
              MIT License
            </AppButton>
          </div>
        </div>

        <div class="settings-section">
          <h2 class="section-heading">Privacy</h2>
          <div class="privacy-card">
            <div class="privacy-badge">100% Local-Only</div>
            <p>
              Keytastrophe never logs keystrokes to disk, makes zero network
              requests, and collects no analytics or telemetry. Captured keys
              exist only in memory for the floating HUD and can be paused
              instantly before typing sensitive text.
            </p>
          </div>
        </div>

        <div class="settings-section">
          <h2 class="section-heading">Custom Themes Directory</h2>
          <div class="settings-group">
            <div class="row row--stackable">
              <div class="row-copy">
                <span class="row-title">Single-file .json themes folder</span>
                <code class="path-code">
                  {{ themesDir || "Available when running the desktop app" }}
                </code>
              </div>
              <AppButton
                size="sm"
                variant="secondary"
                :loading="isPending('openThemesFolder')"
                @click="onOpenThemesFolderFromAbout"
              >
                Open Themes Folder
              </AppButton>
            </div>
          </div>
        </div>

        <div v-if="themeCredits.length > 0" class="settings-section">
          <h2 class="section-heading">Theme Credits</h2>
          <div class="credits-card">
            <p class="credits-intro">
              Built-in color schemes are adapted from these open-source palettes:
            </p>
            <ul class="credits-list">
              <li v-for="credit in themeCredits" :key="`${credit.label}-${credit.author}`">
                <strong>{{ credit.label }}</strong>
                <span>{{ credit.author }}</span>
              </li>
            </ul>
          </div>
        </div>

        <div class="settings-section">
          <h2 class="section-heading">Reset</h2>
          <div class="settings-group">
            <div class="row">
              <div class="row-copy">
                <span class="row-title">Reset All Settings</span>
                <span class="row-detail">
                  Restores HUD layout, capture toggles, global shortcuts, and
                  active theme to factory defaults. Your custom theme files
                  remain untouched.
                </span>
              </div>

              <div v-if="confirmingReset" class="confirm-inline">
                <AppButton
                  size="sm"
                  variant="ghost"
                  :disabled="isPending('resetAllSettings')"
                  @click="confirmingReset = false"
                >
                  Cancel
                </AppButton>
                <AppButton
                  size="sm"
                  variant="danger"
                  :loading="isPending('resetAllSettings')"
                  @click="onConfirmResetAllSettings"
                >
                  Confirm Reset
                </AppButton>
              </div>

              <AppButton
                v-else
                size="sm"
                variant="secondary"
                :disabled="controlsDisabled"
                @click="confirmingReset = true"
              >
                Reset All Settings
              </AppButton>
            </div>
          </div>
        </div>
      </section>
    </main>

    <!-- One-File Theme Editor Modal -->
    <ThemeEditorModal
      :open="editorOpen"
      :mode="editorMode"
      :initial-theme="editorInitialTheme"
      :existing-ids="existingThemeIds"
      :hud-size="currentSettings.hudSize"
      :hud-opacity="draftHudOpacity"
      :key-count="draftKeyCount"
      :key-label-style="currentSettings.keyLabelStyle"
      :collapse-repeats="currentSettings.collapseRepeats"
      :show-modifiers="currentSettings.showModifiers"
      :uppercase-letters="currentSettings.uppercaseLetters"
      :chord-grouping="currentSettings.chordGrouping"
      :platform="platform"
      :save-custom-theme="saveCustomTheme"
      :export-theme-json="exportThemeJson"
      @close="editorOpen = false"
      @saved="onEditorSaved"
    />
  </div>
</template>

<style scoped>
.settings-shell {
  --ease-out: cubic-bezier(0.23, 1, 0.32, 1);

  display: flex;
  flex-direction: column;
  min-height: 100vh;
  background: var(--st-ui-window-bg);
  color: var(--st-ui-fg);
  font-size: 13px;
  line-height: 1.35;
}

/* ── Sticky Header ──────────────────────────────────────────────────── */

.settings-header {
  position: sticky;
  top: 0;
  z-index: 30;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  height: 52px;
  padding: 0 20px;
  border-bottom: 1px solid var(--st-ui-separator);
  background: color-mix(in srgb, var(--st-ui-window-bg) 88%, transparent);
  backdrop-filter: blur(14px);
  -webkit-backdrop-filter: blur(14px);
}

.brand {
  display: inline-flex;
  flex: none;
  align-items: center;
  gap: 8px;
}

.brand-logo {
  display: block;
  width: 24px;
  height: 24px;
  border-radius: 6px;
  object-fit: cover;
  box-shadow: 0 1px 3px rgba(0, 0, 0, 0.22);
}

.brand-name {
  font-size: 13.5px;
  font-weight: 650;
  letter-spacing: -0.015em;
  color: var(--st-ui-fg);
}

.tab-nav {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  padding: 3px;
  border: 1px solid var(--st-ui-border);
  border-radius: 10px;
  background: var(--st-ui-surface);
}

.tab-btn {
  height: 28px;
  padding: 0 11px;
  border: 1px solid transparent;
  border-radius: 7px;
  background: transparent;
  color: var(--st-ui-fg-muted);
  font-size: 12px;
  font-weight: 500;
  white-space: nowrap;
  cursor: pointer;
  transition:
    background-color 140ms var(--ease-out),
    color 140ms ease,
    border-color 140ms ease,
    transform 100ms var(--ease-out);
}

@media (hover: hover) and (pointer: fine) {
  .tab-btn:hover:not(.is-active) {
    background: var(--st-ui-surface-hover);
    color: var(--st-ui-fg);
  }
}

.tab-btn.is-active {
  background: var(--st-ui-control-bg);
  border-color: var(--st-ui-control-border);
  color: var(--st-ui-fg);
  font-weight: 600;
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.12);
}

.tab-btn:active {
  transform: scale(0.98);
}

/* ── Main Content ───────────────────────────────────────────────────── */

.settings-main {
  width: 100%;
  max-width: 760px;
  margin: 0 auto;
  padding: 18px 20px 32px;
  display: grid;
  gap: 16px;
}

.tab-panel {
  display: grid;
  gap: 18px;
}

/* ── Permission, Error & Loading Banners ────────────────────────────── */

.permission-banner {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 10px 14px;
  padding: 11px 13px;
  border: 1px solid color-mix(in srgb, var(--st-ui-warning) 50%, var(--st-ui-border));
  border-radius: 11px;
  background: color-mix(in srgb, var(--st-ui-warning) 13%, transparent);
  font-size: 12px;
}

.permission-banner-copy {
  display: flex;
  align-items: flex-start;
  gap: 9px;
  flex: 1 1 260px;
  min-width: 0;
}

.permission-banner-copy div {
  display: grid;
  gap: 2px;
}

.permission-banner-copy span {
  font-size: 11.5px;
  color: var(--st-ui-fg-muted);
}

.permission-dot {
  display: grid;
  flex: none;
  place-items: center;
  width: 19px;
  height: 19px;
  margin-top: 1px;
  border-radius: 50%;
  background: var(--st-ui-warning);
  color: #11111b;
  font-size: 11px;
  font-weight: 800;
}

.permission-banner-actions {
  display: flex;
  flex: none;
  align-items: center;
  gap: 6px;
}

.error-banner {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 10px 12px;
  border: 1px solid color-mix(in srgb, var(--st-ui-danger) 42%, var(--st-ui-border));
  border-radius: 10px;
  background: color-mix(in srgb, var(--st-ui-danger) 12%, transparent);
  color: var(--st-ui-fg);
  font-size: 12px;
}

.error-banner-copy {
  display: flex;
  align-items: center;
  gap: 9px;
  min-width: 0;
}

.error-dot {
  display: grid;
  flex: none;
  place-items: center;
  width: 18px;
  height: 18px;
  border-radius: 50%;
  background: var(--st-ui-danger);
  color: var(--st-ui-danger-fg);
  font-size: 11px;
  font-weight: 700;
}

.error-banner-actions {
  display: flex;
  flex: none;
  align-items: center;
  gap: 6px;
}

.error-dismiss {
  display: grid;
  place-items: center;
  width: 24px;
  height: 24px;
  padding: 0;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--st-ui-fg-muted);
  font-size: 17px;
  line-height: 1;
  cursor: pointer;
}

.error-dismiss:hover {
  background: var(--st-ui-surface-hover);
  color: var(--st-ui-fg);
}

.loading-strip {
  padding: 8px 12px;
  border: 1px solid var(--st-ui-border);
  border-radius: 9px;
  background: var(--st-ui-surface);
  color: var(--st-ui-fg-muted);
  font-size: 12px;
}

.wayland-card {
  display: grid;
  gap: 4px;
  padding: 11px 13px;
  border: 1px solid color-mix(in srgb, var(--st-ui-warning) 44%, var(--st-ui-border));
  border-radius: 11px;
  background: color-mix(in srgb, var(--st-ui-warning) 10%, transparent);
  font-size: 12px;
}

.wayland-card p {
  margin: 0;
  font-size: 11.5px;
  line-height: 1.45;
  color: var(--st-ui-fg-muted);
}

/* ── Grouped Settings Rows ──────────────────────────────────────────── */

.settings-section {
  display: grid;
  gap: 8px;
}

.section-heading-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding-inline: 2px;
}

.section-heading-actions {
  display: flex;
  align-items: center;
  gap: 6px;
}

.section-heading {
  margin: 0;
  padding-inline: 4px;
  font-size: 12.5px;
  font-weight: 600;
  letter-spacing: -0.01em;
  color: var(--st-ui-fg);
}

.settings-group {
  border: 1px solid var(--st-ui-border);
  border-radius: 12px;
  background: var(--st-ui-surface);
  overflow: hidden;
}

.row {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  min-height: 48px;
  padding: 10px 14px;
}

.row + .row::before {
  position: absolute;
  top: 0;
  right: 14px;
  left: 14px;
  height: 1px;
  background: var(--st-ui-separator);
  content: "";
}

.row--stackable {
  flex-wrap: wrap;
}

.row-copy {
  display: grid;
  gap: 2px;
  min-width: 0;
}

.row-title {
  font-size: 13px;
  font-weight: 500;
  color: var(--st-ui-fg);
}

.row-detail {
  font-size: 11.5px;
  line-height: 1.4;
  color: var(--st-ui-fg-muted);
}

.row-error {
  font-size: 11px;
  color: var(--st-ui-danger);
}

.row-status {
  font-size: 11px;
  color: var(--st-ui-success);
}

/* ── Global Shortcuts Recorder ──────────────────────────────────────── */

.shortcut-controls {
  display: inline-flex;
  flex: none;
  align-items: center;
  gap: 5px;
}

.shortcut-recorder {
  min-width: 116px;
  height: 28px;
  padding: 0 10px;
  border: 1px solid var(--st-ui-control-border);
  border-radius: 7px;
  background: var(--st-ui-control-bg);
  color: var(--st-ui-control-fg);
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
  font-size: 11.5px;
  font-weight: 600;
  cursor: pointer;
  transition:
    border-color 140ms ease,
    background-color 140ms ease,
    box-shadow 140ms ease;
}

.shortcut-recorder:hover:not(:disabled) {
  background: var(--st-ui-control-bg-hover);
}

.shortcut-recorder.is-recording {
  border-color: var(--st-ui-accent);
  background: color-mix(in srgb, var(--st-ui-accent) 16%, var(--st-ui-control-bg));
  color: var(--st-ui-accent);
  box-shadow: 0 0 0 2px color-mix(in srgb, var(--st-ui-accent) 28%, transparent);
}

.shortcut-recorder:disabled {
  opacity: 0.48;
  cursor: not-allowed;
}

.shortcut-warning {
  margin: 0;
  padding: 0 4px;
  font-size: 11.5px;
  color: var(--st-ui-warning);
}

/* ── Screen Anchor 6-Position Grid ──────────────────────────────────── */

.anchor-card {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 260px;
  align-items: center;
  gap: 16px;
  padding: 14px;
  border: 1px solid var(--st-ui-border);
  border-radius: 12px;
  background: var(--st-ui-surface);
}

.anchor-copy {
  display: grid;
  gap: 5px;
}

.anchor-title {
  margin: 0;
  font-size: 13px;
  font-weight: 600;
  color: var(--st-ui-fg);
}

.anchor-detail {
  margin: 0;
  font-size: 11.5px;
  line-height: 1.45;
  color: var(--st-ui-fg-muted);
}

.monitor-frame {
  padding: 8px;
  border: 1.5px solid var(--st-ui-border);
  border-radius: 11px;
  background: var(--st-ui-window-bg);
  box-shadow: inset 0 1px 0 color-mix(in srgb, var(--st-ui-fg) 6%, transparent);
}

.monitor-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  grid-template-rows: repeat(2, 48px);
  gap: 6px;
}

.anchor-cell {
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  padding: 6px;
  border: 1px solid var(--st-ui-border);
  border-radius: 7px;
  background: var(--st-ui-surface);
  color: var(--st-ui-fg-muted);
  cursor: pointer;
  transition:
    background-color 140ms ease,
    border-color 140ms ease,
    color 140ms ease,
    transform 100ms var(--ease-out);
}

.anchor-cell--top-left,
.anchor-cell--bottom-left {
  align-items: flex-start;
}

.anchor-cell--top-center,
.anchor-cell--bottom-center {
  align-items: center;
}

.anchor-cell--top-right,
.anchor-cell--bottom-right {
  align-items: flex-end;
}

.anchor-cell--bottom-left,
.anchor-cell--bottom-center,
.anchor-cell--bottom-right {
  flex-direction: column-reverse;
}

@media (hover: hover) and (pointer: fine) {
  .anchor-cell:hover:not(:disabled):not(.is-active) {
    background: var(--st-ui-surface-hover);
    border-color: color-mix(in srgb, var(--st-ui-fg-muted) 40%, var(--st-ui-border));
    color: var(--st-ui-fg);
  }
}

.anchor-cell.is-active {
  background: color-mix(in srgb, var(--st-ui-accent) 16%, var(--st-ui-surface));
  border-color: var(--st-ui-accent);
  color: var(--st-ui-fg);
}

.anchor-cell:active:not(:disabled) {
  transform: scale(0.96);
}

.anchor-cell:disabled {
  opacity: 0.48;
  cursor: not-allowed;
}

.anchor-pill {
  width: 24px;
  height: 7px;
  border-radius: 999px;
  background: var(--st-ui-switch-off-bg);
  transition: background-color 140ms ease;
}

.anchor-cell.is-active .anchor-pill {
  background: var(--st-ui-accent);
}

.anchor-cell-label {
  font-size: 9.5px;
  font-weight: 600;
  line-height: 1;
  white-space: nowrap;
}

/* ── Permissions ────────────────────────────────────────────────────── */

.perm-title-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.perm-badge {
  display: inline-flex;
  align-items: center;
  height: 18px;
  padding: 0 7px;
  border-radius: 999px;
  font-size: 10.5px;
  font-weight: 600;
}

.perm-badge.is-granted {
  background: color-mix(in srgb, var(--st-ui-success) 16%, transparent);
  color: var(--st-ui-success);
}

.perm-badge.is-missing {
  background: color-mix(in srgb, var(--st-ui-warning) 18%, transparent);
  color: var(--st-ui-warning);
}

.perm-badge.is-neutral {
  background: var(--st-ui-surface-hover);
  color: var(--st-ui-fg-muted);
}

.perm-badge.is-error {
  background: color-mix(in srgb, var(--st-ui-danger) 16%, transparent);
  color: var(--st-ui-danger);
}

.perm-recovery-actions {
  display: flex;
  flex-wrap: wrap;
  flex: none;
  align-items: center;
  gap: 6px;
}

/* ── About ──────────────────────────────────────────────────────────── */

.about-hero {
  display: flex;
  align-items: center;
  gap: 16px;
  padding: 18px;
  border: 1px solid var(--st-ui-border);
  border-radius: 14px;
  background: var(--st-ui-surface);
}

.about-logo {
  display: block;
  flex: none;
  width: 52px;
  height: 52px;
  border-radius: 13px;
  object-fit: cover;
  box-shadow: 0 4px 12px rgba(0, 0, 0, 0.24);
}

.about-copy {
  display: grid;
  gap: 4px;
}

.about-title-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}

.about-title {
  margin: 0;
  font-size: 17px;
  font-weight: 700;
  letter-spacing: -0.02em;
}

.version-pill {
  display: inline-flex;
  align-items: center;
  height: 20px;
  padding: 0 8px;
  border-radius: 999px;
  background: color-mix(in srgb, var(--st-ui-accent) 16%, transparent);
  color: var(--st-ui-accent);
  font-size: 11px;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
}

.license-pill {
  display: inline-flex;
  align-items: center;
  height: 20px;
  padding: 0 8px;
  border-radius: 999px;
  background: var(--st-ui-surface-hover);
  color: var(--st-ui-fg-muted);
  font-size: 11px;
  font-weight: 600;
}

.about-subtitle {
  margin: 0;
  font-size: 12.5px;
  line-height: 1.45;
  color: var(--st-ui-fg-muted);
}

.links-grid {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}

.privacy-card {
  display: grid;
  gap: 8px;
  padding: 13px 14px;
  border: 1px solid var(--st-ui-border);
  border-radius: 12px;
  background: var(--st-ui-surface);
}

.privacy-badge {
  justify-self: start;
  display: inline-flex;
  align-items: center;
  height: 20px;
  padding: 0 8px;
  border-radius: 999px;
  background: color-mix(in srgb, var(--st-ui-success) 16%, transparent);
  color: var(--st-ui-success);
  font-size: 11px;
  font-weight: 600;
}

.privacy-card p {
  margin: 0;
  font-size: 12px;
  line-height: 1.5;
  color: var(--st-ui-fg-muted);
}

.credits-card {
  display: grid;
  gap: 10px;
  padding: 13px 14px;
  border: 1px solid var(--st-ui-border);
  border-radius: 12px;
  background: var(--st-ui-surface);
}

.credits-intro {
  margin: 0;
  font-size: 12px;
  color: var(--st-ui-fg-muted);
}

.credits-list {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(185px, 1fr));
  gap: 6px 12px;
  margin: 0;
  padding: 0;
  list-style: none;
}

.credits-list li {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 8px;
  padding: 5px 8px;
  border-radius: 7px;
  background: var(--st-ui-window-bg);
  border: 1px solid var(--st-ui-border);
  font-size: 11.5px;
}

.credits-list strong {
  font-weight: 600;
  color: var(--st-ui-fg);
}

.credits-list span {
  font-size: 11px;
  color: var(--st-ui-fg-muted);
  text-align: right;
}

.path-code {
  display: block;
  margin-top: 2px;
  padding: 4px 7px;
  border-radius: 6px;
  background: var(--st-ui-window-bg);
  border: 1px solid var(--st-ui-border);
  color: var(--st-ui-fg-muted);
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
  font-size: 11px;
  word-break: break-all;
  user-select: text;
  -webkit-user-select: text;
}

.confirm-inline {
  display: inline-flex;
  flex: none;
  align-items: center;
  gap: 6px;
}

@media (max-width: 600px) {
  .settings-header {
    padding: 0 14px;
  }

  .brand-name {
    display: none;
  }

  .anchor-card {
    grid-template-columns: 1fr;
  }
}
</style>
