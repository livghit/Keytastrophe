<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import {
  prepareImportedThemePayload,
  type CustomThemeDiagnostic,
  type ThemeMutationResult,
} from "../composables/useTheme";
import { themeToCssVars } from "../themes/applyTheme";
import { findThemeById } from "../themes/registry";
import type {
  ThemeAppearance,
  ThemeDefinition,
  ThemeEntry,
} from "../themes/schema";
import AppButton from "./ui/AppButton.vue";
import AppSegmented, { type SegmentedOption } from "./ui/AppSegmented.vue";
import AppSelect, { type SelectOption } from "./ui/AppSelect.vue";
import AppSwitch from "./ui/AppSwitch.vue";

type ThemeFilter = "all" | "dark" | "light" | "custom";

interface Props {
  allThemes: readonly ThemeEntry[];
  customThemeErrors: readonly CustomThemeDiagnostic[];
  activeThemeId: string;
  syncThemeWithSystem: boolean;
  systemAppearance: ThemeAppearance;
  lightThemeId: string;
  darkThemeId: string;
  themeId: string;
  previewOverrideId?: string | null;
  disabled?: boolean;
  syncBusy?: boolean;
  importThemeJson: (
    rawJson: string,
    fallbackFileName?: string,
  ) => Promise<ThemeMutationResult>;
  deleteCustomTheme: (id: string) => Promise<void>;
  openThemesFolder: () => Promise<string>;
  refreshCustomThemes: () => Promise<void>;
  exportThemeJson: (themeOrId: ThemeDefinition | string) => string;
}

const props = withDefaults(defineProps<Props>(), {
  previewOverrideId: null,
  disabled: false,
  syncBusy: false,
});

const emit = defineEmits<{
  toggleSync: [value: boolean];
  selectTheme: [entry: ThemeEntry];
  assignSlot: [slot: ThemeAppearance, themeId: string];
  previewTheme: [entry: ThemeEntry | null];
  switchToManualTheme: [entry: ThemeEntry];
  createTheme: [];
  duplicateTheme: [entry: ThemeEntry];
  editTheme: [entry: ThemeEntry];
}>();

interface PendingImportItem {
  fileName: string;
  rawJson: string;
  payload: ThemeDefinition;
  existing: ThemeEntry;
}

const searchQuery = ref("");
const activeFilter = ref<ThemeFilter>("all");
const fileInputRef = ref<HTMLInputElement | null>(null);
const dragDepth = ref(0);
const isDragOver = computed(() => dragDepth.value > 0);
const isRefreshing = ref(false);
const isOpeningFolder = ref(false);
const isImporting = ref(false);
const confirmingDeleteId = ref<string | null>(null);
const deletingId = ref<string | null>(null);
const dismissedPairKey = ref<string | null>(null);
const lastPickedId = ref<string | null>(null);
const oppositeSlotNotice = ref<{
  entry: ThemeEntry;
  slot: ThemeAppearance;
} | null>(null);
const pendingImportOverwrite = ref<{
  collisions: PendingImportItem[];
  alreadyImported: ThemeEntry[];
  failures: string[];
} | null>(null);
const statusNotice = ref<{
  kind: "success" | "error";
  text: string;
  applyEntry?: ThemeEntry;
} | null>(null);

const deleteCancelRefs = new Map<string, HTMLButtonElement>();

function setDeleteCancelRef(id: string, el: unknown) {
  if (el instanceof HTMLButtonElement) {
    deleteCancelRefs.set(id, el);
  } else {
    deleteCancelRefs.delete(id);
  }
}

watch(confirmingDeleteId, (nextId) => {
  if (nextId) {
    void nextTick(() => {
      deleteCancelRefs.get(nextId)?.focus();
    });
  }
});

watch(
  () => props.syncThemeWithSystem,
  (synced) => {
    if (!synced) {
      oppositeSlotNotice.value = null;
      emit("previewTheme", null);
    }
  },
);

const lightThemes = computed(() =>
  props.allThemes.filter((entry) => entry.definition.appearance === "light"),
);

const darkThemes = computed(() =>
  props.allThemes.filter((entry) => entry.definition.appearance === "dark"),
);

const customThemesCount = computed(
  () => props.allThemes.filter((entry) => entry.source === "custom").length,
);

const lightSlotTheme = computed(() =>
  findThemeById(props.lightThemeId, lightThemes.value),
);

const darkSlotTheme = computed(() =>
  findThemeById(props.darkThemeId, darkThemes.value),
);

// Guard `<AppSelect>` against dangling IDs if an active custom theme file was
// deleted externally on disk.
const effectiveLightSelectId = computed(
  () =>
    lightSlotTheme.value?.definition.id ??
    lightThemes.value[0]?.definition.id ??
    "",
);

const effectiveDarkSelectId = computed(
  () =>
    darkSlotTheme.value?.definition.id ??
    darkThemes.value[0]?.definition.id ??
    "",
);

const lightSlotMissing = computed(
  () => lightThemes.value.length > 0 && !lightSlotTheme.value,
);

const darkSlotMissing = computed(
  () => darkThemes.value.length > 0 && !darkSlotTheme.value,
);

const lightSelectOptions = computed<SelectOption<string>[]>(() =>
  lightThemes.value.map((entry) => ({
    value: entry.definition.id,
    label: entry.definition.name,
  })),
);

const darkSelectOptions = computed<SelectOption<string>[]>(() =>
  darkThemes.value.map((entry) => ({
    value: entry.definition.id,
    label: entry.definition.name,
  })),
);

/**
 * When Follow System Appearance is enabled and the user picks a theme with a
 * reciprocal `pairId` whose counterpart isn't assigned to the opposite slot,
 * offer a 1-click "Pair with <Pair Name>" chip.
 */
const pairSuggestion = computed<{
  source: ThemeEntry;
  target: ThemeEntry;
  slot: ThemeAppearance;
  key: string;
} | null>(() => {
  if (!props.syncThemeWithSystem) {
    return null;
  }

  const candidates: (ThemeEntry | undefined)[] = [
    lastPickedId.value
      ? findThemeById(lastPickedId.value, props.allThemes)
      : undefined,
    props.systemAppearance === "light"
      ? lightSlotTheme.value
      : darkSlotTheme.value,
    props.systemAppearance === "light"
      ? darkSlotTheme.value
      : lightSlotTheme.value,
  ];

  for (const source of candidates) {
    const pairId = source?.definition.pairId;
    if (!source || !pairId) {
      continue;
    }
    const target = findThemeById(pairId, props.allThemes);
    if (!target || target.definition.appearance === source.definition.appearance) {
      continue;
    }
    const targetSlot = target.definition.appearance;
    const currentAssigned =
      targetSlot === "light" ? props.lightThemeId : props.darkThemeId;
    if (currentAssigned === target.definition.id) {
      continue;
    }
    const key = `${source.definition.id}->${target.definition.id}`;
    if (dismissedPairKey.value === key) {
      return null;
    }
    return { source, target, slot: targetSlot, key };
  }

  return null;
});

const filterOptions = computed<SegmentedOption<ThemeFilter>[]>(() => [
  { value: "all", label: "All", count: props.allThemes.length },
  { value: "dark", label: "Dark", count: darkThemes.value.length },
  { value: "light", label: "Light", count: lightThemes.value.length },
  { value: "custom", label: "Custom", count: customThemesCount.value },
]);

const filteredThemes = computed(() => {
  const query = searchQuery.value.trim().toLowerCase();

  return props.allThemes.filter((entry) => {
    if (activeFilter.value === "dark" && entry.definition.appearance !== "dark") {
      return false;
    }
    if (activeFilter.value === "light" && entry.definition.appearance !== "light") {
      return false;
    }
    if (activeFilter.value === "custom" && entry.source !== "custom") {
      return false;
    }

    if (!query) {
      return true;
    }

    const haystack = [
      entry.definition.name,
      entry.definition.id,
      entry.definition.family ?? "",
      entry.definition.author ?? "",
      entry.definition.description ?? "",
      ...(entry.definition.tags ?? []),
    ]
      .join(" ")
      .toLowerCase();

    return haystack.includes(query);
  });
});

function isCardActive(entry: ThemeEntry): boolean {
  const id = entry.definition.id;
  if (props.syncThemeWithSystem) {
    return id === effectiveLightSelectId.value || id === effectiveDarkSelectId.value;
  }
  return id === props.activeThemeId;
}

function cardActiveBadge(entry: ThemeEntry): string | null {
  const id = entry.definition.id;
  if (props.syncThemeWithSystem) {
    const isLight = id === effectiveLightSelectId.value;
    const isDark = id === effectiveDarkSelectId.value;
    if (isLight && isDark) {
      return "Active";
    }
    if (isLight) {
      return "Light";
    }
    if (isDark) {
      return "Dark";
    }
    return null;
  }
  return id === props.activeThemeId ? "Active" : null;
}

function onCardClick(entry: ThemeEntry) {
  if (props.disabled) {
    return;
  }
  lastPickedId.value = entry.definition.id;
  dismissedPairKey.value = null;
  emit("selectTheme", entry);

  if (
    props.syncThemeWithSystem &&
    entry.definition.appearance !== props.systemAppearance
  ) {
    oppositeSlotNotice.value = {
      entry,
      slot: entry.definition.appearance,
    };
  } else {
    oppositeSlotNotice.value = null;
    if (props.previewOverrideId) {
      emit("previewTheme", null);
    }
  }
}

function onSlotChange(slot: ThemeAppearance, id: string) {
  lastPickedId.value = id;
  dismissedPairKey.value = null;
  emit("assignSlot", slot, id);
  const picked = findThemeById(id, props.allThemes);
  if (picked && slot !== props.systemAppearance) {
    oppositeSlotNotice.value = { entry: picked, slot };
  } else {
    oppositeSlotNotice.value = null;
    if (props.previewOverrideId) {
      emit("previewTheme", null);
    }
  }
}

function onToggleOppositePreview() {
  if (!oppositeSlotNotice.value) {
    return;
  }
  const target = oppositeSlotNotice.value.entry;
  if (props.previewOverrideId === target.definition.id) {
    emit("previewTheme", null);
  } else {
    emit("previewTheme", target);
  }
}

function onSwitchToManualNow() {
  if (!oppositeSlotNotice.value) {
    return;
  }
  const target = oppositeSlotNotice.value.entry;
  oppositeSlotNotice.value = null;
  emit("previewTheme", null);
  emit("switchToManualTheme", target);
}

function dismissOppositeNotice() {
  oppositeSlotNotice.value = null;
  if (props.previewOverrideId) {
    emit("previewTheme", null);
  }
}

function applyPairSuggestion() {
  if (!pairSuggestion.value) {
    return;
  }
  emit(
    "assignSlot",
    pairSuggestion.value.slot,
    pairSuggestion.value.target.definition.id,
  );
}

function onExport(entry: ThemeEntry) {
  try {
    const json = props.exportThemeJson(entry.definition);
    const blob = new Blob([json], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const anchor = document.createElement("a");
    anchor.href = url;
    anchor.download = `${entry.definition.id}.json`;
    document.body.appendChild(anchor);
    anchor.click();
    anchor.remove();
    window.setTimeout(() => URL.revokeObjectURL(url), 5000);
    statusNotice.value = {
      kind: "success",
      text: `Exported ${entry.definition.id}.json to your Downloads folder.`,
    };
  } catch (cause) {
    statusNotice.value = {
      kind: "error",
      text: `Could not export theme: ${cause instanceof Error ? cause.message : String(cause)}`,
    };
  }
}

async function onCopyJson(entry: ThemeEntry) {
  try {
    const json = props.exportThemeJson(entry.definition);
    await navigator.clipboard.writeText(json);
    statusNotice.value = {
      kind: "success",
      text: `Copied "${entry.definition.name}" JSON to clipboard.`,
    };
  } catch (cause) {
    statusNotice.value = {
      kind: "error",
      text: `Could not copy JSON: ${cause instanceof Error ? cause.message : String(cause)}`,
    };
  }
}

async function onConfirmDelete(entry: ThemeEntry) {
  if (deletingId.value) {
    return;
  }
  deletingId.value = entry.definition.id;
  try {
    await props.deleteCustomTheme(entry.definition.id);
    confirmingDeleteId.value = null;
    statusNotice.value = {
      kind: "success",
      text: `Deleted custom theme "${entry.definition.name}".`,
    };
  } catch (cause) {
    statusNotice.value = {
      kind: "error",
      text: `Could not delete "${entry.definition.name}": ${cause instanceof Error ? cause.message : String(cause)}`,
    };
  } finally {
    deletingId.value = null;
  }
}

function revealImportedEntryIfHidden(entries: readonly ThemeEntry[]) {
  if (entries.length === 0) {
    return;
  }
  const anyHidden = entries.some((entry) => {
    const query = searchQuery.value.trim().toLowerCase();
    if (activeFilter.value === "dark" && entry.definition.appearance !== "dark") {
      return true;
    }
    if (activeFilter.value === "light" && entry.definition.appearance !== "light") {
      return true;
    }
    if (query) {
      const haystack = [
        entry.definition.name,
        entry.definition.id,
        entry.definition.family ?? "",
        entry.definition.author ?? "",
        entry.definition.description ?? "",
        ...(entry.definition.tags ?? []),
      ]
        .join(" ")
        .toLowerCase();
      if (!haystack.includes(query)) {
        return true;
      }
    }
    return false;
  });

  if (anyHidden) {
    searchQuery.value = "";
    activeFilter.value = "all";
  }
}

function finalizeImportFeedback(
  imported: ThemeEntry[],
  failures: string[],
) {
  revealImportedEntryIfHidden(imported);
  const importedNames = imported.map((e) => e.definition.name);
  const singleOrLatest = imported[imported.length - 1];

  if (failures.length > 0 && importedNames.length === 0) {
    statusNotice.value = {
      kind: "error",
      text: failures.join(" · "),
    };
  } else if (failures.length > 0) {
    statusNotice.value = {
      kind: "error",
      text: `Imported ${importedNames.join(", ")}. Failed: ${failures.join(" · ")}`,
      applyEntry: singleOrLatest,
    };
  } else if (importedNames.length > 0) {
    statusNotice.value = {
      kind: "success",
      text:
        importedNames.length === 1
          ? `Imported "${importedNames[0]}".`
          : `Imported ${importedNames.length} themes: ${importedNames.join(", ")}.`,
      applyEntry: singleOrLatest,
    };
  }
}

function triggerFileImport() {
  fileInputRef.value?.click();
}

async function importFiles(files: FileList | File[]) {
  const list = Array.from(files);
  if (list.length === 0 || isImporting.value) {
    return;
  }

  isImporting.value = true;
  pendingImportOverwrite.value = null;
  const imported: ThemeEntry[] = [];
  const collisions: PendingImportItem[] = [];
  const failures: string[] = [];

  try {
    for (const file of list) {
      if (
        !file.name.toLowerCase().endsWith(".json") &&
        file.type !== "application/json"
      ) {
        failures.push(`${file.name}: expected a .json theme file`);
        continue;
      }

      const rawJson = await file.text();
      const prepared = prepareImportedThemePayload(rawJson, file.name);
      if (!prepared.ok) {
        failures.push(
          `${file.name}: ${prepared.errors[0] ?? "Invalid theme file"}`,
        );
        continue;
      }

      const existing = findThemeById(prepared.payload.id, props.allThemes);
      if (existing) {
        collisions.push({
          fileName: file.name,
          rawJson,
          payload: prepared.payload,
          existing,
        });
        continue;
      }

      const result = await props.importThemeJson(rawJson, file.name);
      if (result.ok) {
        imported.push(result.entry);
      } else {
        failures.push(
          `${file.name}: ${result.errors[0] ?? "Invalid theme file"}`,
        );
      }
    }

    if (collisions.length > 0) {
      pendingImportOverwrite.value = {
        collisions,
        alreadyImported: imported,
        failures,
      };
      return;
    }

    finalizeImportFeedback(imported, failures);
  } catch (cause) {
    statusNotice.value = {
      kind: "error",
      text: `Import failed: ${cause instanceof Error ? cause.message : String(cause)}`,
    };
  } finally {
    isImporting.value = false;
  }
}

async function confirmPendingOverwrite() {
  const pending = pendingImportOverwrite.value;
  if (!pending || isImporting.value) {
    return;
  }
  isImporting.value = true;
  const imported = [...pending.alreadyImported];
  const failures = [...pending.failures];

  try {
    for (const item of pending.collisions) {
      const result = await props.importThemeJson(item.rawJson, item.fileName);
      if (result.ok) {
        imported.push(result.entry);
      } else {
        failures.push(
          `${item.fileName}: ${result.errors[0] ?? "Invalid theme file"}`,
        );
      }
    }
    pendingImportOverwrite.value = null;
    finalizeImportFeedback(imported, failures);
  } catch (cause) {
    statusNotice.value = {
      kind: "error",
      text: `Import failed: ${cause instanceof Error ? cause.message : String(cause)}`,
    };
  } finally {
    isImporting.value = false;
  }
}

function cancelPendingOverwrite() {
  const pending = pendingImportOverwrite.value;
  pendingImportOverwrite.value = null;
  if (pending && (pending.alreadyImported.length > 0 || pending.failures.length > 0)) {
    finalizeImportFeedback(pending.alreadyImported, pending.failures);
  }
}

function onApplyNoticeEntry() {
  const entry = statusNotice.value?.applyEntry;
  if (!entry) {
    return;
  }
  statusNotice.value = null;
  onCardClick(entry);
}

async function onFileSelected(event: Event) {
  const input = event.target as HTMLInputElement;
  if (input.files && input.files.length > 0) {
    await importFiles(input.files);
  }
  input.value = "";
}

function onDragEnter(event: DragEvent) {
  if (!event.dataTransfer?.types.includes("Files")) {
    return;
  }
  event.preventDefault();
  dragDepth.value += 1;
}

function onDragOver(event: DragEvent) {
  if (!event.dataTransfer?.types.includes("Files")) {
    return;
  }
  event.preventDefault();
  event.dataTransfer.dropEffect = "copy";
}

function onDragLeave(event: DragEvent) {
  if (!event.dataTransfer?.types.includes("Files")) {
    return;
  }
  dragDepth.value = Math.max(0, dragDepth.value - 1);
}

async function onDrop(event: DragEvent) {
  dragDepth.value = 0;
  if (!event.dataTransfer?.files.length) {
    return;
  }
  event.preventDefault();
  await importFiles(event.dataTransfer.files);
}

function resetDragState() {
  dragDepth.value = 0;
}

function onWindowKeydown(event: KeyboardEvent) {
  if (event.key === "Escape") {
    if (confirmingDeleteId.value) {
      event.preventDefault();
      confirmingDeleteId.value = null;
    } else if (pendingImportOverwrite.value) {
      event.preventDefault();
      cancelPendingOverwrite();
    }
  }
}

onMounted(() => {
  window.addEventListener("dragend", resetDragState);
  window.addEventListener("blur", resetDragState);
  window.addEventListener("keydown", onWindowKeydown);
});

onBeforeUnmount(() => {
  window.removeEventListener("dragend", resetDragState);
  window.removeEventListener("blur", resetDragState);
  window.removeEventListener("keydown", onWindowKeydown);
});

async function handleOpenFolder() {
  if (isOpeningFolder.value) {
    return;
  }
  isOpeningFolder.value = true;
  try {
    await props.openThemesFolder();
  } catch (cause) {
    statusNotice.value = {
      kind: "error",
      text: `Could not open themes folder: ${cause instanceof Error ? cause.message : String(cause)}`,
    };
  } finally {
    isOpeningFolder.value = false;
  }
}

async function handleRefresh() {
  if (isRefreshing.value) {
    return;
  }
  isRefreshing.value = true;
  try {
    await props.refreshCustomThemes();
  } finally {
    isRefreshing.value = false;
  }
}
</script>

<template>
  <div
    class="gallery-root"
    @dragenter="onDragEnter"
    @dragover="onDragOver"
    @dragleave="onDragLeave"
    @drop="onDrop"
  >
    <!-- Drop overlay for drag-and-drop single-file .json themes -->
    <Transition name="drop-fade">
      <div v-if="isDragOver" class="drop-overlay" aria-live="polite">
        <div class="drop-overlay-card">
          <svg viewBox="0 0 24 24" fill="none" aria-hidden="true">
            <path
              d="M12 16V4m0 0l-4 4m4-4l4 4M4 17v1a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-1"
              stroke="currentColor"
              stroke-width="1.8"
              stroke-linecap="round"
              stroke-linejoin="round"
            />
          </svg>
          <strong>Drop .json theme file to import</strong>
          <span>Single-file Keytastrophe themes load immediately</span>
        </div>
      </div>
    </Transition>

    <!-- Follow system appearance card -->
    <section class="sync-card" aria-label="Appearance synchronization">
      <div class="sync-header">
        <div class="sync-copy">
          <div class="sync-title-row">
            <label for="sync-system-appearance" class="sync-title">
              Follow system appearance
            </label>
            <span class="sync-os-pill">
              System is {{ systemAppearance === "dark" ? "Dark" : "Light" }}
            </span>
          </div>
          <p class="sync-detail">
            Automatically switch between your chosen Light and Dark themes when
            system appearance changes.
          </p>
        </div>
        <AppSwitch
          id="sync-system-appearance"
          :model-value="syncThemeWithSystem"
          :disabled="disabled"
          :busy="syncBusy"
          @update:model-value="emit('toggleSync', $event)"
        />
      </div>

      <div v-if="syncThemeWithSystem" class="sync-slots">
        <div
          class="slot-box"
          :class="{ 'is-current': systemAppearance === 'light' }"
        >
          <div class="slot-head">
            <span class="slot-label">
              <svg viewBox="0 0 16 16" fill="none" aria-hidden="true">
                <circle cx="8" cy="8" r="3" stroke="currentColor" stroke-width="1.4" />
                <path
                  d="M8 1.5v1.6M8 12.9v1.6M1.5 8h1.6M12.9 8h1.6M3.4 3.4l1.1 1.1M11.5 11.5l1.1 1.1M12.6 3.4l-1.1 1.1M4.5 11.5l-1.1 1.1"
                  stroke="currentColor"
                  stroke-width="1.3"
                  stroke-linecap="round"
                />
              </svg>
              Light theme
            </span>
            <span v-if="lightSlotMissing" class="slot-warn-tag">
              Fallback active
            </span>
            <span v-else-if="systemAppearance === 'light'" class="slot-active-tag">
              Active
            </span>
          </div>
          <div class="slot-picker-row">
            <span
              v-if="lightSlotTheme"
              class="slot-swatches"
              aria-hidden="true"
            >
              <i :style="{ background: lightSlotTheme.resolved.palette.bg }" />
              <i :style="{ background: lightSlotTheme.resolved.palette.accent }" />
              <i :style="{ background: lightSlotTheme.resolved.palette.accentSecondary }" />
            </span>
            <AppSelect
              :model-value="effectiveLightSelectId"
              :options="lightSelectOptions"
              size="sm"
              label="Light appearance theme"
              :disabled="disabled"
              class="slot-select"
              @update:model-value="onSlotChange('light', $event)"
            />
          </div>
        </div>

        <div
          class="slot-box"
          :class="{ 'is-current': systemAppearance === 'dark' }"
        >
          <div class="slot-head">
            <span class="slot-label">
              <svg viewBox="0 0 16 16" fill="none" aria-hidden="true">
                <path
                  d="M13.2 9.8A5.4 5.4 0 0 1 6.2 2.8a5.5 5.5 0 1 0 7 7Z"
                  stroke="currentColor"
                  stroke-width="1.4"
                  stroke-linejoin="round"
                />
              </svg>
              Dark theme
            </span>
            <span v-if="darkSlotMissing" class="slot-warn-tag">
              Fallback active
            </span>
            <span v-else-if="systemAppearance === 'dark'" class="slot-active-tag">
              Active
            </span>
          </div>
          <div class="slot-picker-row">
            <span
              v-if="darkSlotTheme"
              class="slot-swatches"
              aria-hidden="true"
            >
              <i :style="{ background: darkSlotTheme.resolved.palette.bg }" />
              <i :style="{ background: darkSlotTheme.resolved.palette.accent }" />
              <i :style="{ background: darkSlotTheme.resolved.palette.accentSecondary }" />
            </span>
            <AppSelect
              :model-value="effectiveDarkSelectId"
              :options="darkSelectOptions"
              size="sm"
              label="Dark appearance theme"
              :disabled="disabled"
              class="slot-select"
              @update:model-value="onSlotChange('dark', $event)"
            />
          </div>
        </div>
      </div>

      <!-- Opposite-polarity feedback when system sync is enabled -->
      <div
        v-if="oppositeSlotNotice && syncThemeWithSystem"
        class="opposite-slot-bar"
        role="status"
      >
        <div class="opposite-slot-copy">
          Saved <strong>{{ oppositeSlotNotice.entry.definition.name }}</strong>
          to your
          <strong>{{ oppositeSlotNotice.slot === "light" ? "Light" : "Dark" }}</strong>
          slot (system is currently
          {{ systemAppearance === "dark" ? "Dark" : "Light" }}).
        </div>
        <div class="opposite-slot-actions">
          <AppButton
            size="sm"
            variant="secondary"
            @click="onToggleOppositePreview"
          >
            {{
              previewOverrideId === oppositeSlotNotice.entry.definition.id
                ? "Exit Preview"
                : `Preview ${oppositeSlotNotice.slot === "light" ? "Light" : "Dark"}`
            }}
          </AppButton>
          <AppButton
            size="sm"
            variant="primary"
            :disabled="disabled"
            @click="onSwitchToManualNow"
          >
            Switch to Manual Now
          </AppButton>
          <button
            type="button"
            class="pair-dismiss"
            aria-label="Dismiss slot notice"
            @click="dismissOppositeNotice"
          >
            ×
          </button>
        </div>
      </div>

      <!-- Optional 1-click Pair suggestion chip -->
      <div v-if="pairSuggestion" class="pair-chip-bar">
        <div class="pair-chip-info">
          <span class="slot-swatches" aria-hidden="true">
            <i :style="{ background: pairSuggestion.target.resolved.palette.bg }" />
            <i :style="{ background: pairSuggestion.target.resolved.palette.accent }" />
          </span>
          <span>
            Matching {{ pairSuggestion.slot }} counterpart available for
            <strong>{{ pairSuggestion.source.definition.name }}</strong>
          </span>
        </div>
        <div class="pair-chip-actions">
          <AppButton
            size="sm"
            variant="secondary"
            :disabled="disabled"
            @click="applyPairSuggestion"
          >
            Pair with {{ pairSuggestion.target.definition.name }}
          </AppButton>
          <button
            type="button"
            class="pair-dismiss"
            aria-label="Dismiss pairing suggestion"
            @click="dismissedPairKey = pairSuggestion.key"
          >
            ×
          </button>
        </div>
      </div>
    </section>

    <!-- One-file Custom Themes toolbar & search/filter controls -->
    <div class="gallery-controls">
      <div class="controls-top">
        <div class="search-field">
          <svg
            class="search-icon"
            viewBox="0 0 16 16"
            fill="none"
            aria-hidden="true"
          >
            <circle
              cx="7.2"
              cy="7.2"
              r="4.7"
              stroke="currentColor"
              stroke-width="1.5"
            />
            <path
              d="M10.8 10.8L14 14"
              stroke="currentColor"
              stroke-width="1.5"
              stroke-linecap="round"
            />
          </svg>
          <input
            v-model="searchQuery"
            type="search"
            class="search-input"
            placeholder="Search themes, families, or tags…"
            aria-label="Search themes"
          />
          <button
            v-if="searchQuery"
            type="button"
            class="search-clear"
            aria-label="Clear search"
            @click="searchQuery = ''"
          >
            ×
          </button>
        </div>

        <div class="toolbar-actions">
          <AppButton
            variant="primary"
            size="sm"
            @click="emit('createTheme')"
          >
            + New Theme
          </AppButton>
          <AppButton
            variant="secondary"
            size="sm"
            :loading="isImporting"
            title="Import a single-file .json theme (or drop anywhere here)"
            @click="triggerFileImport"
          >
            Import .json
          </AppButton>
          <AppButton
            variant="ghost"
            size="sm"
            :loading="isOpeningFolder"
            title="Open custom themes folder"
            @click="handleOpenFolder"
          >
            Open Folder
          </AppButton>
          <AppButton
            variant="ghost"
            size="sm"
            :loading="isRefreshing"
            title="Reload custom themes from disk"
            aria-label="Reload custom themes"
            @click="handleRefresh"
          >
            Reload
          </AppButton>
          <input
            ref="fileInputRef"
            type="file"
            accept=".json,application/json"
            multiple
            class="hidden-file-input"
            @change="onFileSelected"
          />
        </div>
      </div>

      <div class="controls-bottom">
        <AppSegmented
          v-model="activeFilter"
          :options="filterOptions"
          size="sm"
          label="Filter themes"
        />
        <span class="count-badge">
          {{
            filteredThemes.length === allThemes.length
              ? `${allThemes.length} themes`
              : `${filteredThemes.length} of ${allThemes.length}`
          }}
        </span>
      </div>
    </div>

    <!-- Import overwrite confirmation card -->
    <section
      v-if="pendingImportOverwrite"
      class="overwrite-card"
      role="alert"
      aria-label="Confirm theme overwrite"
    >
      <div class="overwrite-copy">
        <strong>
          {{
            pendingImportOverwrite.collisions.length === 1
              ? `Overwrite existing theme "${pendingImportOverwrite.collisions[0].existing.definition.name}"?`
              : `Overwrite ${pendingImportOverwrite.collisions.length} existing themes?`
          }}
        </strong>
        <p>
          <template
            v-for="(item, idx) in pendingImportOverwrite.collisions"
            :key="item.payload.id"
          >
            <span v-if="idx > 0">, </span>
            <code>{{ item.payload.id }}.json</code>
            ({{
              item.existing.source === "builtin"
                ? "overrides built-in"
                : "replaces custom file"
            }})
          </template>
        </p>
      </div>
      <div class="overwrite-actions">
        <AppButton
          size="sm"
          variant="ghost"
          :disabled="isImporting"
          @click="cancelPendingOverwrite"
        >
          Cancel
        </AppButton>
        <AppButton
          size="sm"
          variant="danger"
          :loading="isImporting"
          @click="confirmPendingOverwrite"
        >
          Overwrite & Import
        </AppButton>
      </div>
    </section>

    <!-- Import / action inline feedback -->
    <div
      v-if="statusNotice"
      class="inline-notice"
      :class="`inline-notice--${statusNotice.kind}`"
      :role="statusNotice.kind === 'error' ? 'alert' : 'status'"
    >
      <span>{{ statusNotice.text }}</span>
      <div class="inline-notice-actions">
        <AppButton
          v-if="statusNotice.applyEntry"
          size="sm"
          variant="secondary"
          :disabled="disabled"
          @click="onApplyNoticeEntry"
        >
          Apply
        </AppButton>
        <button
          type="button"
          class="inline-notice-close"
          aria-label="Dismiss notification"
          @click="statusNotice = null"
        >
          ×
        </button>
      </div>
    </div>

    <!-- Inline diagnostics for broken custom theme .json files -->
    <section
      v-if="customThemeErrors.length > 0"
      class="diagnostics-card"
      aria-label="Custom theme file issues"
    >
      <div class="diagnostics-head">
        <strong>
          {{ customThemeErrors.length }} custom theme
          {{ customThemeErrors.length === 1 ? "file has" : "files have" }}
          validation issues
        </strong>
        <AppButton size="sm" variant="ghost" @click="handleOpenFolder">
          Inspect folder
        </AppButton>
      </div>
      <ul class="diagnostics-list">
        <li v-for="diag in customThemeErrors" :key="diag.filePath || diag.fileName">
          <code>{{ diag.fileName }}</code>
          <span>{{ diag.error }}</span>
        </li>
      </ul>
    </section>

    <!-- Theme cards grid -->
    <div v-if="filteredThemes.length > 0" class="theme-grid">
      <article
        v-for="entry in filteredThemes"
        :key="entry.definition.id"
        class="theme-card"
        :class="{ 'is-active': isCardActive(entry) }"
      >
        <button
          type="button"
          class="theme-card-select"
          :disabled="disabled"
          :aria-pressed="isCardActive(entry)"
          @click="onCardClick(entry)"
        >
          <!-- Visual mini-HUD + keycap preview strip -->
          <div
            class="card-stage"
            :class="`card-stage--${entry.resolved.appearance}`"
            :style="themeToCssVars(entry.resolved)"
          >
            <div
              class="card-mini-hud"
              :data-surface="entry.resolved.hud.surfaceMode"
              :data-appearance="entry.resolved.appearance"
            >
              <span class="mini-cap mini-cap--mod">⌘</span>
              <span class="mini-cap">K</span>
              <span class="mini-cap mini-cap--act">↩</span>
            </div>

            <span
              v-if="cardActiveBadge(entry)"
              class="card-active-pill"
              :title="
                syncThemeWithSystem
                  ? `Assigned to ${cardActiveBadge(entry)} slot`
                  : 'Currently active theme'
              "
            >
              <svg viewBox="0 0 12 12" fill="none" aria-hidden="true">
                <path
                  d="M2.5 6.2L4.8 8.5L9.5 3.6"
                  stroke="currentColor"
                  stroke-width="1.6"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                />
              </svg>
              <span>{{ cardActiveBadge(entry) }}</span>
            </span>
          </div>

          <!-- Card metadata -->
          <div class="card-body">
            <div class="card-title-row">
              <span class="card-name">{{ entry.definition.name }}</span>
              <div class="card-pills">
                <span class="meta-pill">
                  {{ entry.definition.appearance === "dark" ? "Dark" : "Light" }}
                </span>
                <span
                  v-if="entry.resolved.hud.surfaceMode === 'native-glass'"
                  class="meta-pill meta-pill--accent"
                >
                  Glass
                </span>
                <span
                  v-if="entry.source === 'custom'"
                  class="meta-pill meta-pill--custom"
                >
                  Custom
                </span>
              </div>
            </div>

            <div class="card-sub-row">
              <span class="card-author">
                {{
                  entry.definition.family ||
                  entry.definition.author ||
                  entry.definition.id
                }}
              </span>
              <span class="card-swatches" aria-hidden="true">
                <i :style="{ background: entry.resolved.palette.bg }" />
                <i :style="{ background: entry.resolved.palette.surface }" />
                <i :style="{ background: entry.resolved.palette.fg }" />
                <i :style="{ background: entry.resolved.palette.accent }" />
                <i :style="{ background: entry.resolved.palette.accentSecondary }" />
              </span>
            </div>
          </div>
        </button>

        <!-- Quick actions footer -->
        <div class="card-actions">
          <template v-if="confirmingDeleteId === entry.definition.id">
            <span class="delete-prompt">Delete file?</span>
            <div class="delete-prompt-btns">
              <button
                :ref="(el) => setDeleteCancelRef(entry.definition.id, el)"
                type="button"
                class="card-action-btn"
                :disabled="deletingId === entry.definition.id"
                @click.stop="confirmingDeleteId = null"
              >
                Cancel
              </button>
              <button
                type="button"
                class="card-action-btn card-action-btn--danger"
                :disabled="deletingId === entry.definition.id"
                @click.stop="onConfirmDelete(entry)"
              >
                {{ deletingId === entry.definition.id ? "Deleting…" : "Confirm" }}
              </button>
            </div>
          </template>

          <template v-else>
            <button
              type="button"
              class="card-action-btn"
              title="Duplicate as a custom theme"
              @click.stop="emit('duplicateTheme', entry)"
            >
              Duplicate
            </button>

            <button
              v-if="entry.source === 'custom'"
              type="button"
              class="card-action-btn"
              title="Edit custom theme"
              @click.stop="emit('editTheme', entry)"
            >
              Edit
            </button>

            <button
              type="button"
              class="card-action-btn"
              title="Copy theme JSON to clipboard"
              @click.stop="onCopyJson(entry)"
            >
              Copy
            </button>

            <button
              type="button"
              class="card-action-btn"
              title="Export single-file .json"
              @click.stop="onExport(entry)"
            >
              Export
            </button>

            <button
              v-if="entry.source === 'custom'"
              type="button"
              class="card-action-btn card-action-btn--danger-subtle"
              title="Delete custom theme"
              @click.stop="confirmingDeleteId = entry.definition.id"
            >
              Delete
            </button>
          </template>
        </div>
      </article>
    </div>

    <!-- Empty state -->
    <div v-else class="empty-state">
      <template v-if="activeFilter === 'custom' && customThemesCount === 0 && !searchQuery">
        <p class="empty-title">No custom themes yet</p>
        <p class="empty-detail">
          Create a single-file theme from scratch, duplicate any built-in
          scheme, or drop a <code>.json</code> theme file anywhere here.
        </p>
        <div class="empty-actions">
          <AppButton variant="primary" size="sm" @click="emit('createTheme')">
            + New Theme
          </AppButton>
          <AppButton variant="secondary" size="sm" @click="triggerFileImport">
            Import .json
          </AppButton>
        </div>
      </template>
      <template v-else>
        <p class="empty-title">No themes match "{{ searchQuery }}"</p>
        <p class="empty-detail">
          Try a different keyword or clear the active filter.
        </p>
        <AppButton
          variant="secondary"
          size="sm"
          @click="
            searchQuery = '';
            activeFilter = 'all';
          "
        >
          Clear filters
        </AppButton>
      </template>
    </div>
  </div>
</template>

<style scoped>
.gallery-root {
  --ease-out: cubic-bezier(0.23, 1, 0.32, 1);

  position: relative;
  display: grid;
  gap: 14px;
}

/* ── Drag-and-drop overlay ──────────────────────────────────────────── */

.drop-overlay {
  position: fixed;
  inset: 0;
  z-index: 60;
  display: grid;
  place-items: center;
  padding: 24px;
  background: color-mix(in srgb, var(--st-ui-window-bg) 82%, transparent);
  backdrop-filter: blur(8px);
  -webkit-backdrop-filter: blur(8px);
  pointer-events: none;
}

.drop-overlay-card {
  display: grid;
  justify-items: center;
  gap: 6px;
  padding: 28px 36px;
  border: 2px dashed var(--st-ui-accent);
  border-radius: 16px;
  background: var(--st-ui-surface);
  color: var(--st-ui-fg);
  text-align: center;
  box-shadow: 0 16px 40px rgba(0, 0, 0, 0.24);
}

.drop-overlay-card svg {
  width: 28px;
  height: 28px;
  color: var(--st-ui-accent);
}

.drop-overlay-card strong {
  font-size: 14px;
  font-weight: 600;
}

.drop-overlay-card span {
  font-size: 12px;
  color: var(--st-ui-fg-muted);
}

.drop-fade-enter-active,
.drop-fade-leave-active {
  transition: opacity 160ms var(--ease-out);
}

.drop-fade-enter-from,
.drop-fade-leave-to {
  opacity: 0;
}

/* ── Follow System Appearance Card ──────────────────────────────────── */

.sync-card {
  display: grid;
  gap: 12px;
  padding: 13px 14px;
  border: 1px solid var(--st-ui-border);
  border-radius: 12px;
  background: var(--st-ui-surface);
}

.sync-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 14px;
}

.sync-copy {
  display: grid;
  gap: 3px;
}

.sync-title-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}

.sync-title {
  font-size: 13px;
  font-weight: 600;
  color: var(--st-ui-fg);
}

.sync-os-pill {
  display: inline-flex;
  align-items: center;
  height: 18px;
  padding: 0 7px;
  border-radius: 999px;
  background: color-mix(in srgb, var(--st-ui-accent) 14%, transparent);
  color: var(--st-ui-accent);
  font-size: 10.5px;
  font-weight: 600;
}

.sync-detail {
  margin: 0;
  font-size: 11.5px;
  line-height: 1.4;
  color: var(--st-ui-fg-muted);
}

.sync-slots {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 10px;
  padding-top: 10px;
  border-top: 1px solid var(--st-ui-separator);
}

.slot-box {
  display: grid;
  gap: 7px;
  padding: 9px 10px;
  border: 1px solid var(--st-ui-border);
  border-radius: 10px;
  background: var(--st-ui-window-bg);
  transition: border-color 140ms ease;
}

.slot-box.is-current {
  border-color: color-mix(in srgb, var(--st-ui-accent) 55%, var(--st-ui-border));
}

.slot-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.slot-label {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  font-size: 11.5px;
  font-weight: 600;
  color: var(--st-ui-fg);
}

.slot-label svg {
  width: 13px;
  height: 13px;
  color: var(--st-ui-fg-muted);
}

.slot-active-tag {
  font-size: 10px;
  font-weight: 600;
  color: var(--st-ui-accent);
}

.slot-warn-tag {
  font-size: 10px;
  font-weight: 600;
  color: var(--st-ui-warning);
}

.slot-picker-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.slot-swatches {
  display: inline-flex;
  flex: none;
  align-items: center;
}

.slot-swatches i {
  width: 11px;
  height: 11px;
  border-radius: 50%;
  border: 1px solid var(--st-ui-border);
}

.slot-swatches i + i {
  margin-left: -3px;
}

.slot-select {
  flex: 1;
  min-width: 0;
}

.opposite-slot-bar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 9px 11px;
  border: 1px solid color-mix(in srgb, var(--st-ui-accent) 44%, var(--st-ui-border));
  border-radius: 9px;
  background: color-mix(in srgb, var(--st-ui-accent) 12%, transparent);
  font-size: 11.5px;
  color: var(--st-ui-fg);
}

.opposite-slot-copy {
  min-width: 0;
  line-height: 1.4;
}

.opposite-slot-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
}

.pair-chip-bar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 8px 10px;
  border: 1px solid color-mix(in srgb, var(--st-ui-accent) 32%, var(--st-ui-border));
  border-radius: 9px;
  background: color-mix(in srgb, var(--st-ui-accent) 9%, transparent);
  font-size: 11.5px;
  color: var(--st-ui-fg);
}

.pair-chip-info {
  display: flex;
  align-items: center;
  gap: 8px;
}

.pair-chip-actions {
  display: flex;
  align-items: center;
  gap: 4px;
}

.pair-dismiss {
  display: grid;
  place-items: center;
  width: 24px;
  height: 24px;
  padding: 0;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--st-ui-fg-muted);
  font-size: 16px;
  line-height: 1;
  cursor: pointer;
}

.pair-dismiss:hover {
  background: var(--st-ui-surface-hover);
  color: var(--st-ui-fg);
}

/* ── Gallery Controls & Toolbar ─────────────────────────────────────── */

.gallery-controls {
  display: grid;
  gap: 10px;
}

.controls-top {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.search-field {
  position: relative;
  display: flex;
  flex: 1 1 200px;
  align-items: center;
}

.search-icon {
  position: absolute;
  left: 9px;
  width: 14px;
  height: 14px;
  color: var(--st-ui-fg-muted);
  pointer-events: none;
}

.search-input {
  width: 100%;
  height: 30px;
  padding: 0 28px 0 30px;
  border: 1px solid var(--st-ui-control-border);
  border-radius: 8px;
  background: var(--st-ui-control-bg);
  color: var(--st-ui-control-fg);
  font-size: 12.5px;
  user-select: text;
  -webkit-user-select: text;
  transition:
    border-color 140ms ease,
    background-color 140ms ease;
}

.search-input::placeholder {
  color: var(--st-ui-fg-muted);
}

.search-input:focus-visible {
  outline: 2px solid var(--st-ui-focus-ring);
  outline-offset: 1px;
  border-color: var(--st-ui-focus-ring);
}

.search-clear {
  position: absolute;
  right: 5px;
  display: grid;
  place-items: center;
  width: 20px;
  height: 20px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: var(--st-ui-fg-muted);
  font-size: 15px;
  line-height: 1;
  cursor: pointer;
}

.search-clear:hover {
  background: var(--st-ui-surface-hover);
  color: var(--st-ui-fg);
}

.toolbar-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
}

.hidden-file-input {
  display: none;
}

.controls-bottom {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}

.count-badge {
  font-size: 11.5px;
  font-weight: 500;
  font-variant-numeric: tabular-nums;
  color: var(--st-ui-fg-muted);
}

/* ── Overwrite Confirmation, Inline Notice & Diagnostics ────────────── */

.overwrite-card {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 10px 12px;
  border: 1px solid color-mix(in srgb, var(--st-ui-warning) 52%, var(--st-ui-border));
  border-radius: 10px;
  background: color-mix(in srgb, var(--st-ui-warning) 12%, transparent);
  font-size: 12px;
}

.overwrite-copy {
  display: grid;
  gap: 3px;
  min-width: 0;
}

.overwrite-copy p {
  margin: 0;
  font-size: 11.5px;
  color: var(--st-ui-fg-muted);
}

.overwrite-copy code {
  padding: 1px 4px;
  border-radius: 4px;
  background: var(--st-ui-surface);
  color: var(--st-ui-fg);
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
  font-size: 11px;
}

.overwrite-actions {
  display: flex;
  flex: none;
  align-items: center;
  gap: 6px;
}

.inline-notice {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 8px 12px;
  border-radius: 9px;
  font-size: 12px;
  line-height: 1.35;
}

.inline-notice--success {
  border: 1px solid color-mix(in srgb, var(--st-ui-success) 36%, var(--st-ui-border));
  background: color-mix(in srgb, var(--st-ui-success) 12%, transparent);
  color: var(--st-ui-fg);
}

.inline-notice--error {
  border: 1px solid color-mix(in srgb, var(--st-ui-danger) 42%, var(--st-ui-border));
  background: color-mix(in srgb, var(--st-ui-danger) 12%, transparent);
  color: var(--st-ui-fg);
}

.inline-notice-actions {
  display: inline-flex;
  flex: none;
  align-items: center;
  gap: 6px;
}

.inline-notice-close {
  flex: none;
  width: 22px;
  height: 22px;
  padding: 0;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--st-ui-fg-muted);
  font-size: 16px;
  line-height: 1;
  cursor: pointer;
}

.inline-notice-close:hover {
  color: var(--st-ui-fg);
}

.diagnostics-card {
  display: grid;
  gap: 8px;
  padding: 10px 12px;
  border: 1px solid color-mix(in srgb, var(--st-ui-warning) 44%, var(--st-ui-border));
  border-radius: 10px;
  background: color-mix(in srgb, var(--st-ui-warning) 10%, transparent);
}

.diagnostics-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  font-size: 12px;
  color: var(--st-ui-fg);
}

.diagnostics-list {
  display: grid;
  gap: 5px;
  margin: 0;
  padding: 0;
  list-style: none;
  font-size: 11.5px;
}

.diagnostics-list li {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: 6px;
  color: var(--st-ui-fg-muted);
}

.diagnostics-list code {
  padding: 1px 5px;
  border-radius: 4px;
  background: var(--st-ui-surface);
  color: var(--st-ui-fg);
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
  font-size: 11px;
}

/* ── Theme Cards Grid ───────────────────────────────────────────────── */

.theme-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(264px, 1fr));
  gap: 11px;
}

.theme-card {
  display: flex;
  flex-direction: column;
  border: 1px solid var(--st-ui-border);
  border-radius: 12px;
  background: var(--st-ui-surface);
  overflow: hidden;
  transition:
    border-color 140ms ease,
    box-shadow 160ms var(--ease-out);
}

@media (hover: hover) and (pointer: fine) {
  .theme-card:hover {
    border-color: color-mix(in srgb, var(--st-ui-fg-muted) 38%, var(--st-ui-border));
  }
}

.theme-card.is-active {
  border-color: var(--st-ui-accent);
  box-shadow: 0 0 0 1.5px var(--st-ui-accent);
}

.theme-card-select {
  display: flex;
  flex: 1;
  flex-direction: column;
  width: 100%;
  padding: 0;
  border: 0;
  background: transparent;
  color: inherit;
  text-align: left;
  cursor: pointer;
}

.theme-card-select:disabled {
  cursor: not-allowed;
  opacity: 0.6;
}

.theme-card-select:focus-visible {
  outline: 2px solid var(--st-ui-focus-ring);
  outline-offset: -2px;
  border-radius: 11px 11px 0 0;
}

.card-stage {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  height: 66px;
  padding: 10px 12px;
  overflow: hidden;
}

.card-stage--dark {
  background:
    radial-gradient(circle at 20% 25%, rgba(92, 134, 255, 0.24), transparent 56%),
    radial-gradient(circle at 80% 80%, rgba(168, 96, 255, 0.22), transparent 58%),
    #11141e;
}

.card-stage--light {
  background:
    radial-gradient(circle at 20% 25%, rgba(125, 178, 255, 0.28), transparent 56%),
    radial-gradient(circle at 80% 80%, rgba(244, 188, 224, 0.26), transparent 58%),
    #e9eef6;
}

.card-mini-hud {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 6px 9px;
  border-radius: 12px;
  box-shadow:
    inset 0 0 0 1px var(--st-hud-border),
    inset 0 1px 0 var(--st-hud-highlight),
    0 6px 16px rgba(0, 0, 0, 0.2);
}

.card-mini-hud[data-surface="native-glass"][data-appearance="dark"] {
  background: rgba(30, 30, 34, 0.56);
  backdrop-filter: blur(12px) saturate(160%);
  -webkit-backdrop-filter: blur(12px) saturate(160%);
}

.card-mini-hud[data-surface="native-glass"][data-appearance="light"] {
  background: rgba(248, 248, 252, 0.68);
  backdrop-filter: blur(12px) saturate(160%);
  -webkit-backdrop-filter: blur(12px) saturate(160%);
}

.card-mini-hud[data-surface="translucent"],
.card-mini-hud[data-surface="solid"] {
  background: var(--st-hud-bg);
}

.mini-cap {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 24px;
  height: 24px;
  padding: 0 5px;
  border-radius: 6px;
  background: var(--st-key-bg);
  color: var(--st-key-fg);
  font-family: var(--st-font-family);
  font-size: 11px;
  font-weight: var(--st-key-weight, 500);
  line-height: 1;
  box-shadow:
    inset 0 0 0 0.75px var(--st-key-border),
    inset 0 0.5px 0 var(--st-key-highlight);
}

.mini-cap--mod {
  background: var(--st-key-mod-bg);
  color: var(--st-key-mod-fg);
  box-shadow:
    inset 0 0 0 0.75px var(--st-key-mod-border),
    inset 0 0.5px 0 var(--st-key-mod-highlight);
}

.mini-cap--act {
  background: var(--st-key-act-bg);
  color: var(--st-key-act-fg);
  box-shadow:
    inset 0 0 0 0.75px var(--st-key-latest-border),
    inset 0 0.5px 0 var(--st-key-act-highlight);
}

.card-active-pill {
  position: absolute;
  top: 7px;
  right: 7px;
  display: inline-flex;
  align-items: center;
  gap: 3px;
  height: 20px;
  padding: 0 7px 0 5px;
  border-radius: 999px;
  background: var(--st-ui-accent);
  color: var(--st-ui-accent-fg);
  font-size: 10px;
  font-weight: 700;
  line-height: 1;
  box-shadow: 0 2px 8px rgba(0, 0, 0, 0.28);
}

.card-active-pill svg {
  width: 11px;
  height: 11px;
}

.card-body {
  display: grid;
  gap: 6px;
  padding: 10px 11px;
}

.card-title-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
}

.card-name {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 12.5px;
  font-weight: 600;
  color: var(--st-ui-fg);
}

.card-pills {
  display: inline-flex;
  flex: none;
  align-items: center;
  gap: 4px;
}

.meta-pill {
  display: inline-flex;
  align-items: center;
  height: 17px;
  padding: 0 6px;
  border-radius: 999px;
  background: var(--st-ui-surface-hover);
  color: var(--st-ui-fg-muted);
  font-size: 10px;
  font-weight: 600;
  line-height: 1;
}

.meta-pill--accent {
  background: color-mix(in srgb, var(--st-ui-accent) 16%, transparent);
  color: var(--st-ui-accent);
}

.meta-pill--custom {
  background: color-mix(in srgb, var(--st-ui-success) 16%, transparent);
  color: var(--st-ui-success);
}

.card-sub-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
}

.card-author {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 11px;
  color: var(--st-ui-fg-muted);
}

.card-swatches {
  display: inline-flex;
  flex: none;
  align-items: center;
  gap: 3px;
}

.card-swatches i {
  width: 9px;
  height: 9px;
  border-radius: 50%;
  border: 1px solid var(--st-ui-border);
}

/* ── Card Quick Actions ─────────────────────────────────────────────── */

.card-actions {
  display: flex;
  align-items: center;
  justify-content: flex-end;
  gap: 2px;
  min-height: 29px;
  padding: 3px 6px;
  border-top: 1px solid var(--st-ui-separator);
  background: color-mix(in srgb, var(--st-ui-window-bg) 40%, var(--st-ui-surface));
  opacity: 0.82;
  transition: opacity 140ms ease;
}

.theme-card:hover .card-actions,
.theme-card:focus-within .card-actions {
  opacity: 1;
}

.card-action-btn {
  height: 22px;
  padding: 0 7px;
  border: 0;
  border-radius: 5px;
  background: transparent;
  color: var(--st-ui-fg-muted);
  font-size: 11px;
  font-weight: 500;
  cursor: pointer;
  transition:
    background-color 120ms ease,
    color 120ms ease,
    transform 100ms var(--ease-out);
}

@media (hover: hover) and (pointer: fine) {
  .card-action-btn:hover:not(:disabled) {
    background: var(--st-ui-surface-hover);
    color: var(--st-ui-fg);
  }
}

.card-action-btn:active:not(:disabled) {
  transform: scale(0.96);
}

.card-action-btn--danger-subtle:hover:not(:disabled) {
  background: color-mix(in srgb, var(--st-ui-danger) 14%, transparent);
  color: var(--st-ui-danger);
}

.card-action-btn--danger {
  background: var(--st-ui-danger);
  color: var(--st-ui-danger-fg);
}

.delete-prompt {
  margin-right: auto;
  padding-left: 5px;
  font-size: 11px;
  font-weight: 600;
  color: var(--st-ui-danger);
}

.delete-prompt-btns {
  display: inline-flex;
  align-items: center;
  gap: 4px;
}

/* ── Empty State ────────────────────────────────────────────────────── */

.empty-state {
  display: grid;
  justify-items: center;
  gap: 8px;
  padding: 34px 20px;
  border: 1px dashed var(--st-ui-border);
  border-radius: 12px;
  background: var(--st-ui-surface);
  text-align: center;
}

.empty-title {
  margin: 0;
  font-size: 13px;
  font-weight: 600;
  color: var(--st-ui-fg);
}

.empty-detail {
  max-width: 380px;
  margin: 0;
  font-size: 12px;
  line-height: 1.45;
  color: var(--st-ui-fg-muted);
}

.empty-detail code {
  padding: 1px 5px;
  border-radius: 4px;
  background: var(--st-ui-surface-hover);
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
  font-size: 11px;
}

.empty-actions {
  display: flex;
  gap: 8px;
  margin-top: 4px;
}
</style>
