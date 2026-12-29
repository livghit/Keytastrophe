<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import type {
  HudSize,
  KeyLabelStyle,
} from "../composables/useSettings";
import type { ThemeMutationResult } from "../composables/useTheme";
import {
  THEME_ID_PATTERN,
  createMinimalThemeTemplate,
  resolveTheme,
  validateTheme,
  type HudSurfaceMode,
  type ResolvedTheme,
  type ThemeAppearance,
  type ThemeDefinition,
  type ThemeEntry,
  type ThemePalette,
} from "../themes/schema";
import ThemePreview from "./ThemePreview.vue";
import AppButton from "./ui/AppButton.vue";
import AppSegmented, { type SegmentedOption } from "./ui/AppSegmented.vue";

type EditorMode = "create" | "edit" | "duplicate";
type EditorTab = "visual" | "json";

interface Props {
  open: boolean;
  mode: EditorMode;
  initialTheme: ThemeDefinition | null;
  existingIds: readonly string[];
  hudSize?: HudSize;
  hudOpacity?: number;
  keyCount?: number;
  keyLabelStyle?: KeyLabelStyle;
  collapseRepeats?: boolean;
  showModifiers?: boolean;
  saveCustomTheme: (
    themeOrJson: ThemeDefinition | string,
  ) => Promise<ThemeMutationResult>;
  exportThemeJson: (themeOrId: ThemeDefinition | string) => string;
}

const props = withDefaults(defineProps<Props>(), {
  hudSize: "medium",
  hudOpacity: 1,
  keyCount: 5,
  keyLabelStyle: "auto",
  collapseRepeats: true,
  showModifiers: true,
});

const emit = defineEmits<{
  close: [];
  saved: [payload: { entry: ThemeEntry; apply: boolean }];
}>();

const TAB_OPTIONS: readonly SegmentedOption<EditorTab>[] = [
  { value: "visual", label: "Visual" },
  { value: "json", label: "Single-File JSON" },
];

const APPEARANCE_OPTIONS: readonly SegmentedOption<ThemeAppearance>[] = [
  { value: "dark", label: "Dark" },
  { value: "light", label: "Light" },
];

const SURFACE_OPTIONS: readonly SegmentedOption<HudSurfaceMode>[] = [
  { value: "translucent", label: "Translucent" },
  { value: "solid", label: "Solid" },
  { value: "native-glass", label: "Native Glass" },
];

const PALETTE_FIELDS: readonly {
  key: keyof ThemePalette;
  label: string;
  hint: string;
}[] = [
  { key: "bg", label: "Background", hint: "HUD & window base" },
  { key: "surface", label: "Keycap Surface", hint: "Default keycap fill" },
  { key: "fg", label: "Foreground", hint: "Primary keycap & UI text" },
  { key: "fgMuted", label: "Muted Text", hint: "Secondary captions" },
  { key: "accent", label: "Accent", hint: "Modifiers, active controls" },
  { key: "accentSecondary", label: "Secondary Accent", hint: "Action keys" },
  { key: "border", label: "Border", hint: "Hairline strokes" },
  { key: "danger", label: "Danger", hint: "Alerts & errors" },
];

const editorTab = ref<EditorTab>("visual");
const draft = ref<ThemeDefinition>(createMinimalThemeTemplate());
const rawJson = ref<string>("");
const idManuallyEdited = ref(false);
const lastValidResolved = ref<ResolvedTheme>(
  resolveTheme(createMinimalThemeTemplate()),
);
const isSaving = ref(false);
const saveMode = ref<"save" | "apply" | null>(null);
const saveErrors = ref<string[]>([]);
const copiedFeedback = ref(false);
const modalPanelRef = ref<HTMLElement | null>(null);
const isEditMode = computed(() => props.mode === "edit");
let copiedTimer: ReturnType<typeof setTimeout> | undefined;
let previouslyFocusedElement: HTMLElement | null = null;

const FOCUSABLE_SELECTOR = [
  "a[href]",
  "button:not([disabled])",
  "input:not([disabled]):not([type='hidden'])",
  "select:not([disabled])",
  "textarea:not([disabled])",
  "[tabindex]:not([tabindex='-1'])",
].join(", ");

function deepClone<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T;
}

function slugifyName(name: string): string {
  const cleaned = name
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 48);
  return cleaned || "my-custom-theme";
}

function makeUniqueSlug(base: string): string {
  const safeBase = slugifyName(base).slice(0, 42);
  if (!props.existingIds.includes(safeBase)) {
    return safeBase;
  }
  for (let i = 2; i < 100; i += 1) {
    const candidate = `${safeBase}-${i}`;
    if (!props.existingIds.includes(candidate)) {
      return candidate;
    }
  }
  return `${safeBase}-custom`;
}

function serializeDraft(def: ThemeDefinition): string {
  return `${JSON.stringify(def, null, 2)}\n`;
}

function initEditor() {
  saveErrors.value = [];
  editorTab.value = "visual";

  let seed: ThemeDefinition;
  if (props.initialTheme) {
    seed = deepClone(props.initialTheme);
    if (props.mode === "duplicate") {
      seed.id = makeUniqueSlug(`${seed.id}-custom`);
      seed.name = `${seed.name} Copy`.slice(0, 64);
      seed.author = "You";
      delete seed.$schema;
      delete seed.pairId;
      idManuallyEdited.value = true;
    } else if (props.mode === "edit") {
      idManuallyEdited.value = true;
    } else {
      idManuallyEdited.value = false;
    }
  } else {
    const id = makeUniqueSlug("my-custom-theme");
    seed = createMinimalThemeTemplate({ id, name: "My Custom Theme" });
    idManuallyEdited.value = false;
  }

  draft.value = seed;
  rawJson.value = serializeDraft(seed);

  const check = validateTheme(seed);
  if (check.ok) {
    lastValidResolved.value = resolveTheme(check.theme);
  }
}

watch(
  () => [props.open, props.initialTheme, props.mode] as const,
  ([isOpen], prev) => {
    const wasOpen = prev?.[0] ?? false;
    if (isOpen) {
      if (!wasOpen && typeof document !== "undefined") {
        previouslyFocusedElement =
          document.activeElement instanceof HTMLElement
            ? document.activeElement
            : null;
      }
      initEditor();
      void nextTick(() => {
        modalPanelRef.value?.focus();
      });
    } else if (wasOpen) {
      const target = previouslyFocusedElement;
      previouslyFocusedElement = null;
      if (target && target.isConnected) {
        void nextTick(() => {
          target.focus();
        });
      }
    }
  },
  { immediate: true },
);

const jsonEvaluation = computed<{
  ok: boolean;
  theme?: ThemeDefinition;
  errors: string[];
}>(() => {
  let parsed: unknown;
  try {
    parsed = JSON.parse(rawJson.value);
  } catch (cause) {
    return {
      ok: false,
      errors: [
        `Invalid JSON: ${cause instanceof Error ? cause.message : String(cause)}`,
      ],
    };
  }

  const result = validateTheme(parsed);
  if (!result.ok) {
    return { ok: false, errors: result.errors };
  }
  if (
    isEditMode.value &&
    props.initialTheme &&
    result.theme.id !== props.initialTheme.id
  ) {
    return {
      ok: false,
      errors: [
        `Theme ID cannot be changed while editing ("${props.initialTheme.id}"). Use Duplicate to save under a new ID.`,
      ],
    };
  }
  return { ok: true, theme: result.theme, errors: [] };
});

watch(
  jsonEvaluation,
  (evalResult) => {
    if (evalResult.ok && evalResult.theme) {
      lastValidResolved.value = resolveTheme(evalResult.theme);
    }
  },
  { immediate: true },
);

const previewStaleNotice = computed(() =>
  jsonEvaluation.value.ok ? null : "Fix validation errors to refresh preview",
);

const idIsValid = computed(() => THEME_ID_PATTERN.test(draft.value.id));

const idCollisionWarning = computed(() => {
  if (props.mode === "edit" && props.initialTheme?.id === draft.value.id) {
    return null;
  }
  if (props.existingIds.includes(draft.value.id)) {
    return `A theme with ID "${draft.value.id}" already exists and will be overridden.`;
  }
  return null;
});

const surfaceMode = computed<HudSurfaceMode>(
  () => draft.value.hud?.surfaceMode ?? "translucent",
);

const hasAdvancedOverrides = computed(() => {
  const hud = draft.value.hud;
  const hasExtraHud =
    hud !== undefined &&
    Object.keys(hud).some((key) => key !== "surfaceMode");
  const hasKeycap =
    draft.value.keycap !== undefined &&
    Object.keys(draft.value.keycap).length > 0;
  const hasUi =
    draft.value.ui !== undefined && Object.keys(draft.value.ui).length > 0;
  return hasExtraHud || hasKeycap || hasUi;
});

function syncJsonFromDraft() {
  rawJson.value = serializeDraft(draft.value);
  saveErrors.value = [];
}

function onNameInput(event: Event) {
  const value = (event.target as HTMLInputElement).value;
  draft.value.name = value;
  if (props.mode === "create" && !idManuallyEdited.value) {
    draft.value.id = slugifyName(value);
  }
  syncJsonFromDraft();
}

function onIdInput(event: Event) {
  if (isEditMode.value) {
    return;
  }
  idManuallyEdited.value = true;
  draft.value.id = (event.target as HTMLInputElement).value.trim();
  syncJsonFromDraft();
}

function onAuthorInput(event: Event) {
  const value = (event.target as HTMLInputElement).value;
  if (value.trim().length === 0) {
    delete draft.value.author;
  } else {
    draft.value.author = value;
  }
  syncJsonFromDraft();
}

function onAppearanceChange(value: ThemeAppearance) {
  draft.value.appearance = value;
  syncJsonFromDraft();
}

function onSurfaceModeChange(value: HudSurfaceMode) {
  draft.value.hud = {
    ...(draft.value.hud ?? {}),
    surfaceMode: value,
  };
  syncJsonFromDraft();
}

function onPaletteInput(key: keyof ThemePalette, value: string) {
  draft.value.palette[key] = value;
  syncJsonFromDraft();
}

function clearAdvancedOverrides() {
  const mode = surfaceMode.value;
  draft.value.hud = { surfaceMode: mode };
  delete draft.value.keycap;
  delete draft.value.ui;
  syncJsonFromDraft();
}

function onRawJsonInput(event: Event) {
  rawJson.value = (event.target as HTMLTextAreaElement).value;
  saveErrors.value = [];

  try {
    const parsed = JSON.parse(rawJson.value);
    const result = validateTheme(parsed);
    if (
      result.ok &&
      !(
        isEditMode.value &&
        props.initialTheme &&
        result.theme.id !== props.initialTheme.id
      )
    ) {
      draft.value = deepClone(result.theme);
    }
  } catch {
    // Keep editing raw JSON smoothly without wiping the visual draft.
  }
}

function onFormatJson() {
  if (!jsonEvaluation.value.ok || !jsonEvaluation.value.theme) {
    return;
  }
  rawJson.value = serializeDraft(jsonEvaluation.value.theme);
}

function onResetMinimalTemplate() {
  const preservedId =
    isEditMode.value && props.initialTheme
      ? props.initialTheme.id
      : draft.value.id && THEME_ID_PATTERN.test(draft.value.id)
        ? draft.value.id
        : makeUniqueSlug("my-custom-theme");
  const next = createMinimalThemeTemplate({
    id: preservedId,
    name: draft.value.name.trim() || "My Custom Theme",
    appearance: draft.value.appearance,
    hud: { surfaceMode: surfaceMode.value },
  });
  draft.value = next;
  syncJsonFromDraft();
}

async function onCopyJson() {
  try {
    await navigator.clipboard.writeText(rawJson.value);
    copiedFeedback.value = true;
    clearTimeout(copiedTimer);
    copiedTimer = setTimeout(() => {
      copiedFeedback.value = false;
    }, 1800);
  } catch (cause) {
    saveErrors.value = [
      `Could not copy JSON: ${cause instanceof Error ? cause.message : String(cause)}`,
    ];
  }
}

function onExportJson() {
  const payload =
    jsonEvaluation.value.ok && jsonEvaluation.value.theme
      ? props.exportThemeJson(jsonEvaluation.value.theme)
      : rawJson.value;
  const fileId =
    THEME_ID_PATTERN.test(draft.value.id) ? draft.value.id : "custom-theme";

  const blob = new Blob([payload], { type: "application/json" });
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = `${fileId}.json`;
  document.body.appendChild(anchor);
  anchor.click();
  anchor.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 5000);
}

/**
 * Converts hex or rgb/rgba CSS colors to a 6-digit hex string for `<input type="color">`.
 * Falls back cleanly to `#808080` for unsupported CSS syntaxes.
 */
function cssColorToHex(value: string): string {
  const s = value.trim();
  if (/^#[0-9a-f]{6}$/i.test(s)) {
    return s.toLowerCase();
  }
  if (/^#[0-9a-f]{3,4}$/i.test(s)) {
    const r = s[1] + s[1];
    const g = s[2] + s[2];
    const b = s[3] + s[3];
    return `#${r}${g}${b}`.toLowerCase();
  }
  if (/^#[0-9a-f]{8}$/i.test(s)) {
    return s.slice(0, 7).toLowerCase();
  }
  const match = s.match(
    /^rgba?\(\s*([\d.]+)\s*[,\s]\s*([\d.]+)\s*[,\s]\s*([\d.]+)/i,
  );
  if (match) {
    const hex = [match[1], match[2], match[3]]
      .map((n) =>
        Math.max(0, Math.min(255, Math.round(Number(n))))
          .toString(16)
          .padStart(2, "0"),
      )
      .join("");
    return `#${hex}`;
  }
  return "#808080";
}

async function handleSave(applyImmediately: boolean) {
  if (isSaving.value || !jsonEvaluation.value.ok) {
    return;
  }

  isSaving.value = true;
  saveMode.value = applyImmediately ? "apply" : "save";
  saveErrors.value = [];

  try {
    const result = await props.saveCustomTheme(rawJson.value);
    if (!result.ok) {
      saveErrors.value = result.errors;
      return;
    }
    emit("saved", { entry: result.entry, apply: applyImmediately });
  } finally {
    isSaving.value = false;
    saveMode.value = null;
  }
}

const modalTitle = computed(() => {
  if (props.mode === "edit") {
    return `Edit "${props.initialTheme?.name ?? "Custom Theme"}"`;
  }
  if (props.mode === "duplicate") {
    return `Customize "${props.initialTheme?.name ?? "Theme"}"`;
  }
  return "New Custom Theme";
});

function getFocusableElements(container: HTMLElement): HTMLElement[] {
  return Array.from(
    container.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR),
  ).filter(
    (el) =>
      el.tabIndex >= 0 &&
      !el.hasAttribute("disabled") &&
      el.getClientRects().length > 0,
  );
}

function onWindowKeydown(event: KeyboardEvent) {
  if (!props.open) {
    return;
  }

  if (event.key === "Escape" && !isSaving.value) {
    event.preventDefault();
    emit("close");
    return;
  }

  if (event.key === "Tab" && modalPanelRef.value) {
    const focusable = getFocusableElements(modalPanelRef.value);
    const first = focusable[0];
    const last = focusable[focusable.length - 1];
    if (!first || !last) {
      event.preventDefault();
      modalPanelRef.value.focus();
      return;
    }

    const active = document.activeElement as HTMLElement | null;
    const insideModal = active
      ? modalPanelRef.value.contains(active)
      : false;

    if (event.shiftKey) {
      if (!insideModal || active === first || active === modalPanelRef.value) {
        event.preventDefault();
        last.focus();
      }
    } else if (!insideModal || active === last) {
      event.preventDefault();
      first.focus();
    }
  }
}

onMounted(() => {
  window.addEventListener("keydown", onWindowKeydown);
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", onWindowKeydown);
  clearTimeout(copiedTimer);
  previouslyFocusedElement = null;
});
</script>

<template>
  <Teleport to="body">
    <Transition name="modal">
      <div
        v-if="open"
        class="modal-backdrop"
        @mousedown.self="!isSaving && emit('close')"
      >
        <div
          ref="modalPanelRef"
          class="modal-panel"
          role="dialog"
          aria-modal="true"
          aria-labelledby="theme-editor-title"
          tabindex="-1"
        >
          <!-- Modal Header -->
          <header class="modal-header">
            <div class="modal-title-group">
              <h2 id="theme-editor-title">{{ modalTitle }}</h2>
              <span class="modal-filename">
                {{ idIsValid ? `${draft.id}.json` : "invalid-id.json" }}
              </span>
            </div>
            <button
              type="button"
              class="modal-close"
              aria-label="Close theme editor"
              :disabled="isSaving"
              @click="emit('close')"
            >
              ×
            </button>
          </header>

          <!-- Pinned live preview -->
          <div class="modal-preview-wrap">
            <ThemePreview
              :theme="lastValidResolved"
              :hud-size="hudSize"
              :hud-opacity="hudOpacity"
              :key-count="keyCount"
              :key-label-style="keyLabelStyle"
              :collapse-repeats="collapseRepeats"
              :show-modifiers="showModifiers"
              :stale-notice="previewStaleNotice"
              compact
            />

            <div class="modal-mode-bar">
              <AppSegmented
                v-model="editorTab"
                :options="TAB_OPTIONS"
                size="sm"
                label="Theme editor mode"
              />
              <span
                class="validation-pill"
                :class="jsonEvaluation.ok ? 'is-valid' : 'is-invalid'"
              >
                <i class="validation-dot" aria-hidden="true" />
                {{
                  jsonEvaluation.ok
                    ? "Valid schema v1"
                    : `${jsonEvaluation.errors.length} ${
                        jsonEvaluation.errors.length === 1 ? "issue" : "issues"
                      }`
                }}
              </span>
            </div>
          </div>

          <!-- Scrollable editor body -->
          <div class="modal-body">
            <!-- Visual Editor Tab -->
            <div v-if="editorTab === 'visual'" class="visual-form">
              <div class="field-grid">
                <div class="field">
                  <label for="editor-theme-name">Theme Name</label>
                  <input
                    id="editor-theme-name"
                    type="text"
                    class="text-input"
                    maxlength="64"
                    :value="draft.name"
                    placeholder="Midnight Cobalt"
                    @input="onNameInput"
                  />
                </div>

                <div class="field">
                  <label for="editor-theme-id">Theme ID</label>
                  <input
                    id="editor-theme-id"
                    type="text"
                    class="text-input text-input--mono"
                    :class="{ 'is-error': !idIsValid, 'is-readonly': isEditMode }"
                    maxlength="48"
                    :value="draft.id"
                    :readonly="isEditMode"
                    :aria-readonly="isEditMode ? 'true' : undefined"
                    placeholder="midnight-cobalt"
                    spellcheck="false"
                    @input="onIdInput"
                  />
                  <span v-if="!idIsValid" class="field-error">
                    Use lowercase letters, numbers, and hyphens (e.g. my-theme).
                  </span>
                  <span v-else-if="isEditMode" class="field-hint">
                    Use Duplicate to save under a new ID.
                  </span>
                  <span v-else-if="idCollisionWarning" class="field-warn">
                    {{ idCollisionWarning }}
                  </span>
                </div>

                <div class="field">
                  <label for="editor-theme-author">Author (optional)</label>
                  <input
                    id="editor-theme-author"
                    type="text"
                    class="text-input"
                    maxlength="64"
                    :value="draft.author ?? ''"
                    placeholder="Your name"
                    @input="onAuthorInput"
                  />
                </div>

                <div class="field">
                  <span class="field-label">Appearance</span>
                  <AppSegmented
                    :model-value="draft.appearance"
                    :options="APPEARANCE_OPTIONS"
                    size="sm"
                    block
                    label="Theme appearance"
                    @update:model-value="onAppearanceChange"
                  />
                </div>
              </div>

              <div class="field">
                <span class="field-label">HUD Surface Mode</span>
                <AppSegmented
                  :model-value="surfaceMode"
                  :options="SURFACE_OPTIONS"
                  size="sm"
                  block
                  label="HUD surface mode"
                  @update:model-value="onSurfaceModeChange"
                />
              </div>

              <div v-if="hasAdvancedOverrides" class="overrides-hint">
                <span>
                  This theme includes explicit HUD/keycap/UI overrides from its
                  template. Edit them in the JSON tab, or switch to automatic
                  8-color palette derivation.
                </span>
                <AppButton
                  size="sm"
                  variant="secondary"
                  @click="clearAdvancedOverrides"
                >
                  Derive from palette
                </AppButton>
              </div>

              <div class="palette-section">
                <div class="palette-head">
                  <h3>Core Palette (8 Tokens)</h3>
                  <span>All HUD, keycap, and UI tokens derive automatically</span>
                </div>

                <div class="palette-grid">
                  <div
                    v-for="item in PALETTE_FIELDS"
                    :key="item.key"
                    class="palette-item"
                  >
                    <div class="palette-item-head">
                      <label :for="`palette-${item.key}`">{{ item.label }}</label>
                      <span class="palette-hint">{{ item.hint }}</span>
                    </div>
                    <div class="color-pair">
                      <label
                        class="color-swatch-wrap"
                        :title="`Pick ${item.label} color`"
                      >
                        <span
                          class="color-swatch-fill"
                          :style="{ backgroundColor: draft.palette[item.key] }"
                        />
                        <input
                          type="color"
                          class="color-native"
                          :value="cssColorToHex(draft.palette[item.key])"
                          :aria-label="`${item.label} color picker`"
                          @input="
                            onPaletteInput(
                              item.key,
                              ($event.target as HTMLInputElement).value,
                            )
                          "
                        />
                      </label>
                      <input
                        :id="`palette-${item.key}`"
                        type="text"
                        class="text-input text-input--mono color-text"
                        :value="draft.palette[item.key]"
                        spellcheck="false"
                        @input="
                          onPaletteInput(
                            item.key,
                            ($event.target as HTMLInputElement).value,
                          )
                        "
                      />
                    </div>
                  </div>
                </div>
              </div>
            </div>

            <!-- Single-File JSON Tab -->
            <div v-else class="json-editor">
              <div class="json-toolbar">
                <div class="json-toolbar-left">
                  <AppButton size="sm" variant="secondary" @click="onCopyJson">
                    {{ copiedFeedback ? "Copied!" : "Copy JSON" }}
                  </AppButton>
                  <AppButton size="sm" variant="secondary" @click="onExportJson">
                    Export .json
                  </AppButton>
                  <AppButton
                    size="sm"
                    variant="ghost"
                    :disabled="!jsonEvaluation.ok"
                    @click="onFormatJson"
                  >
                    Format
                  </AppButton>
                </div>
                <AppButton
                  size="sm"
                  variant="ghost"
                  @click="onResetMinimalTemplate"
                >
                  Reset to Minimal Template
                </AppButton>
              </div>

              <textarea
                class="json-textarea"
                :class="{ 'is-error': !jsonEvaluation.ok }"
                :value="rawJson"
                spellcheck="false"
                aria-label="Single-file theme JSON source"
                @input="onRawJsonInput"
              />
            </div>

            <!-- Validation / Save error list -->
            <div
              v-if="!jsonEvaluation.ok || saveErrors.length > 0"
              class="editor-errors"
              role="alert"
            >
              <ul>
                <li v-for="(err, idx) in [...jsonEvaluation.errors, ...saveErrors]" :key="idx">
                  {{ err }}
                </li>
              </ul>
            </div>
          </div>

          <!-- Modal Footer -->
          <footer class="modal-footer">
            <AppButton
              variant="ghost"
              :disabled="isSaving"
              @click="emit('close')"
            >
              Cancel
            </AppButton>
            <div class="modal-footer-right">
              <AppButton
                variant="secondary"
                :disabled="!jsonEvaluation.ok || isSaving"
                :loading="isSaving && saveMode === 'save'"
                @click="handleSave(false)"
              >
                Save
              </AppButton>
              <AppButton
                variant="primary"
                :disabled="!jsonEvaluation.ok || isSaving"
                :loading="isSaving && saveMode === 'apply'"
                @click="handleSave(true)"
              >
                Save & Apply
              </AppButton>
            </div>
          </footer>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.modal-backdrop {
  --ease-out: cubic-bezier(0.23, 1, 0.32, 1);

  position: fixed;
  inset: 0;
  z-index: 100;
  display: grid;
  place-items: center;
  padding: 16px;
  background: rgba(0, 0, 0, 0.52);
  backdrop-filter: blur(6px);
  -webkit-backdrop-filter: blur(6px);
}

.modal-panel {
  display: flex;
  flex-direction: column;
  width: min(620px, 100%);
  max-height: min(92vh, 720px);
  border: 1px solid var(--st-ui-border);
  border-radius: 16px;
  background: var(--st-ui-window-bg);
  color: var(--st-ui-fg);
  box-shadow: 0 24px 64px rgba(0, 0, 0, 0.44);
  overflow: hidden;
  transform-origin: center;
}

.modal-panel:focus {
  outline: none;
}

.modal-enter-active {
  transition: opacity 200ms var(--ease-out);
}

.modal-leave-active {
  transition: opacity 150ms var(--ease-out);
}

.modal-enter-active .modal-panel {
  transition:
    transform 200ms var(--ease-out),
    opacity 200ms var(--ease-out);
}

.modal-leave-active .modal-panel {
  transition:
    transform 150ms var(--ease-out),
    opacity 150ms var(--ease-out);
}

.modal-enter-from,
.modal-leave-to {
  opacity: 0;
}

.modal-enter-from .modal-panel,
.modal-leave-to .modal-panel {
  opacity: 0;
  transform: scale(0.96);
}

/* ── Header ─────────────────────────────────────────────────────────── */

.modal-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 13px 16px;
  border-bottom: 1px solid var(--st-ui-separator);
}

.modal-title-group {
  display: flex;
  align-items: baseline;
  gap: 8px;
  min-width: 0;
}

.modal-title-group h2 {
  margin: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 14px;
  font-weight: 600;
}

.modal-filename {
  flex: none;
  padding: 2px 6px;
  border-radius: 5px;
  background: var(--st-ui-surface);
  color: var(--st-ui-fg-muted);
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
  font-size: 11px;
}

.modal-close {
  display: grid;
  flex: none;
  place-items: center;
  width: 28px;
  height: 28px;
  padding: 0;
  border: 0;
  border-radius: 7px;
  background: transparent;
  color: var(--st-ui-fg-muted);
  font-size: 19px;
  line-height: 1;
  cursor: pointer;
  transition:
    background-color 120ms ease,
    color 120ms ease;
}

.modal-close:hover:not(:disabled) {
  background: var(--st-ui-surface-hover);
  color: var(--st-ui-fg);
}

/* ── Pinned Preview + Mode Tabs ─────────────────────────────────────── */

.modal-preview-wrap {
  display: grid;
  gap: 10px;
  padding: 12px 16px;
  border-bottom: 1px solid var(--st-ui-separator);
  background: var(--st-ui-surface);
}

.modal-mode-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}

.validation-pill {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 22px;
  padding: 0 9px;
  border-radius: 999px;
  font-size: 11px;
  font-weight: 600;
}

.validation-pill.is-valid {
  background: color-mix(in srgb, var(--st-ui-success) 15%, transparent);
  color: var(--st-ui-success);
}

.validation-pill.is-invalid {
  background: color-mix(in srgb, var(--st-ui-danger) 15%, transparent);
  color: var(--st-ui-danger);
}

.validation-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: currentColor;
}

/* ── Body ───────────────────────────────────────────────────────────── */

.modal-body {
  flex: 1;
  min-height: 0;
  padding: 14px 16px;
  overflow-y: auto;
  display: grid;
  gap: 14px;
  align-content: start;
}

.visual-form {
  display: grid;
  gap: 14px;
}

.field-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 11px 12px;
}

.field {
  display: grid;
  gap: 5px;
  align-content: start;
}

.field label,
.field-label {
  font-size: 11.5px;
  font-weight: 600;
  color: var(--st-ui-fg);
}

.text-input {
  width: 100%;
  height: 31px;
  padding: 0 9px;
  border: 1px solid var(--st-ui-control-border);
  border-radius: 8px;
  background: var(--st-ui-control-bg);
  color: var(--st-ui-control-fg);
  font-size: 12.5px;
  user-select: text;
  -webkit-user-select: text;
  transition: border-color 140ms ease;
}

.text-input--mono {
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
  font-size: 11.5px;
}

.text-input:focus-visible {
  outline: 2px solid var(--st-ui-focus-ring);
  outline-offset: 1px;
  border-color: var(--st-ui-focus-ring);
}

.text-input.is-error {
  border-color: var(--st-ui-danger);
}

.text-input.is-readonly {
  background: var(--st-ui-surface);
  color: var(--st-ui-fg-muted);
  cursor: default;
}

.field-hint {
  font-size: 11px;
  color: var(--st-ui-fg-muted);
}

.field-error {
  font-size: 11px;
  color: var(--st-ui-danger);
}

.field-warn {
  font-size: 11px;
  color: var(--st-ui-warning);
}

.overrides-hint {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 9px 11px;
  border: 1px solid var(--st-ui-border);
  border-radius: 10px;
  background: var(--st-ui-surface);
  font-size: 11.5px;
  line-height: 1.4;
  color: var(--st-ui-fg-muted);
}

/* ── Palette Grid ───────────────────────────────────────────────────── */

.palette-section {
  display: grid;
  gap: 10px;
}

.palette-head {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  justify-content: space-between;
  gap: 6px;
}

.palette-head h3 {
  margin: 0;
  font-size: 12.5px;
  font-weight: 600;
}

.palette-head span {
  font-size: 11px;
  color: var(--st-ui-fg-muted);
}

.palette-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 9px 12px;
}

.palette-item {
  display: grid;
  gap: 5px;
  padding: 8px 9px;
  border: 1px solid var(--st-ui-border);
  border-radius: 10px;
  background: var(--st-ui-surface);
}

.palette-item-head {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  gap: 6px;
}

.palette-item-head label {
  font-size: 11.5px;
  font-weight: 600;
  color: var(--st-ui-fg);
}

.palette-hint {
  font-size: 10.5px;
  color: var(--st-ui-fg-muted);
}

.color-pair {
  display: flex;
  align-items: center;
  gap: 7px;
}

.color-swatch-wrap {
  position: relative;
  flex: none;
  width: 28px;
  height: 28px;
  border: 1px solid var(--st-ui-control-border);
  border-radius: 7px;
  background-image:
    linear-gradient(45deg, rgba(128, 128, 128, 0.25) 25%, transparent 25%),
    linear-gradient(-45deg, rgba(128, 128, 128, 0.25) 25%, transparent 25%),
    linear-gradient(45deg, transparent 75%, rgba(128, 128, 128, 0.25) 75%),
    linear-gradient(-45deg, transparent 75%, rgba(128, 128, 128, 0.25) 75%);
  background-size: 8px 8px;
  background-position: 0 0, 0 4px, 4px -4px, -4px 0;
  overflow: hidden;
  cursor: pointer;
}

.color-swatch-fill {
  position: absolute;
  inset: 0;
}

.color-native {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  opacity: 0;
  cursor: pointer;
}

.color-text {
  height: 28px;
  font-size: 11.5px;
}

/* ── JSON Editor ────────────────────────────────────────────────────── */

.json-editor {
  display: grid;
  gap: 10px;
}

.json-toolbar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
}

.json-toolbar-left {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
}

.json-textarea {
  width: 100%;
  min-height: 268px;
  padding: 11px 12px;
  border: 1px solid var(--st-ui-control-border);
  border-radius: 10px;
  background: var(--st-ui-surface);
  color: var(--st-ui-fg);
  font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
  font-size: 11.5px;
  line-height: 1.5;
  resize: vertical;
  user-select: text;
  -webkit-user-select: text;
}

.json-textarea:focus-visible {
  outline: 2px solid var(--st-ui-focus-ring);
  outline-offset: 1px;
  border-color: var(--st-ui-focus-ring);
}

.json-textarea.is-error {
  border-color: var(--st-ui-danger);
}

/* ── Errors & Footer ────────────────────────────────────────────────── */

.editor-errors {
  padding: 9px 12px;
  border: 1px solid color-mix(in srgb, var(--st-ui-danger) 42%, var(--st-ui-border));
  border-radius: 9px;
  background: color-mix(in srgb, var(--st-ui-danger) 11%, transparent);
  color: var(--st-ui-fg);
  font-size: 11.5px;
}

.editor-errors ul {
  display: grid;
  gap: 4px;
  margin: 0;
  padding-left: 16px;
}

.modal-footer {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 12px 16px;
  border-top: 1px solid var(--st-ui-separator);
  background: var(--st-ui-surface);
}

.modal-footer-right {
  display: flex;
  align-items: center;
  gap: 8px;
}
</style>
