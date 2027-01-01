<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import type { HudSize, KeyLabelStyle } from "../../../src/composables/useSettings";
import {
  buildDisplayKeycaps,
  CURATED_SHORTCUTS,
  isModifierRawKey,
  keyboardEventToCanonicalKey,
  type CuratedShortcut,
  type RawStrokeEvent,
} from "../keyMap";
import {
  findShowcaseTheme,
  SHOWCASE_THEMES,
  surfaceModeLabel,
  themeToCssVars,
  type ThemeEntry,
} from "../themes";
import LiveHudBar from "./LiveHudBar.vue";

type ThemeFilter = "all" | "dark" | "light" | "glass";
type StageBackdrop = "dark" | "light";

interface Props {
  activeThemeId: string;
  captureMode?: boolean;
}

const props = withDefaults(defineProps<Props>(), {
  captureMode: false,
});

const emit = defineEmits<{
  "update:activeThemeId": [themeId: string];
}>();

const hudSize = ref<HudSize>("medium");
const labelStyle = ref<KeyLabelStyle>("symbols");
const collapseRepeats = ref(true);
const themeFilter = ref<ThemeFilter>("all");
const stageBackdrop = ref<StageBackdrop>("dark");
const userPinnedBackdrop = ref(false);
const stageFocused = ref(false);
const lastKeyFlash = ref(false);

const MAX_RAW_EVENTS = 24;
const MAX_VISIBLE_KEYS = 7;

let nextEventId = 1;
let chordCounter = 1;
let activeDemoTimers: number[] = [];
let flashTimer: number | null = null;

function createSeedEvents(): RawStrokeEvent[] {
  const base = Date.now() - 400;
  return [
    { id: nextEventId++, raw: "Command", timestamp: base, chordGroup: 1 },
    { id: nextEventId++, raw: "Shift", timestamp: base + 40, chordGroup: 1 },
    { id: nextEventId++, raw: "P", timestamp: base + 85, chordGroup: 1 },
    { id: nextEventId++, raw: "Return", timestamp: base + 220, chordGroup: 2 },
    { id: nextEventId++, raw: "Delete", timestamp: base + 340, chordGroup: 3 },
    { id: nextEventId++, raw: "Delete", timestamp: base + 430, chordGroup: 3 },
    { id: nextEventId++, raw: "Delete", timestamp: base + 520, chordGroup: 3 },
  ];
}

const rawEvents = ref<RawStrokeEvent[]>(createSeedEvents());
chordCounter = 4;

const activeThemeEntry = computed<ThemeEntry>(() =>
  findShowcaseTheme(props.activeThemeId),
);

const pairedThemeEntry = computed<ThemeEntry | null>(() => {
  const pairId = activeThemeEntry.value.definition.pairId;
  if (!pairId) return null;
  const found = findShowcaseTheme(pairId);
  return found.definition.id === pairId ? found : null;
});

const displayKeycaps = computed(() =>
  buildDisplayKeycaps(rawEvents.value, {
    maxKeys: MAX_VISIBLE_KEYS,
    collapseRepeats: collapseRepeats.value,
    labelStyle: labelStyle.value,
    platform: "macos",
  }),
);

const darkCount = computed(
  () => SHOWCASE_THEMES.filter((t) => t.definition.appearance === "dark").length,
);
const lightCount = computed(
  () => SHOWCASE_THEMES.filter((t) => t.definition.appearance === "light").length,
);
const glassCount = computed(
  () =>
    SHOWCASE_THEMES.filter((t) => t.resolved.hud.surfaceMode === "native-glass")
      .length,
);

const filterTabs = computed<
  readonly { value: ThemeFilter; label: string; count: number }[]
>(() => [
  { value: "all", label: "All", count: SHOWCASE_THEMES.length },
  { value: "dark", label: "Dark", count: darkCount.value },
  { value: "light", label: "Light", count: lightCount.value },
  { value: "glass", label: "Glass", count: glassCount.value },
]);

const filteredThemes = computed(() => {
  return SHOWCASE_THEMES.filter((entry) => {
    if (themeFilter.value === "dark") {
      return entry.definition.appearance === "dark";
    }
    if (themeFilter.value === "light") {
      return entry.definition.appearance === "light";
    }
    if (themeFilter.value === "glass") {
      return entry.resolved.hud.surfaceMode === "native-glass";
    }
    return true;
  });
});

const sizeOptions: readonly { value: HudSize; label: string }[] = [
  { value: "compact", label: "Compact" },
  { value: "medium", label: "Comfortable" },
  { value: "large", label: "Large" },
];

const labelOptions: readonly { value: KeyLabelStyle; label: string }[] = [
  { value: "symbols", label: "Symbols" },
  { value: "text", label: "Text" },
];

function cancelDemoPlayback(): void {
  for (const timer of activeDemoTimers) {
    window.clearTimeout(timer);
  }
  activeDemoTimers = [];
}

function triggerPulse(): void {
  lastKeyFlash.value = true;
  if (flashTimer !== null) {
    window.clearTimeout(flashTimer);
  }
  flashTimer = window.setTimeout(() => {
    lastKeyFlash.value = false;
    flashTimer = null;
  }, 420);
}

function pushRawStroke(raw: string, newChord = false): void {
  const now = Date.now();
  const prev = rawEvents.value[rawEvents.value.length - 1];

  if (newChord || !prev || now - prev.timestamp > 550) {
    chordCounter += 1;
  }

  rawEvents.value = [
    ...rawEvents.value,
    {
      id: nextEventId++,
      raw,
      timestamp: now,
      chordGroup: chordCounter,
    },
  ].slice(-MAX_RAW_EVENTS);

  triggerPulse();
}

function playShortcut(shortcut: CuratedShortcut): void {
  cancelDemoPlayback();

  // Keep consecutive single-key taps (like F12) in-place so repeat collapse
  // increments ×2, ×3 cleanly; multi-step chords start fresh for clarity.
  const isSingleStep = shortcut.steps.length === 1;
  if (!isSingleStep) {
    rawEvents.value = [];
  }

  const reducedMotion =
    typeof window !== "undefined" &&
    window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  for (const step of shortcut.steps) {
    const delay = reducedMotion ? 0 : step.delayMs;
    if (delay === 0) {
      pushRawStroke(step.raw, step.newChord);
    } else {
      const id = window.setTimeout(() => {
        pushRawStroke(step.raw, step.newChord);
      }, delay);
      activeDemoTimers.push(id);
    }
  }
}

function clearHud(): void {
  cancelDemoPlayback();
  rawEvents.value = [];
}

function selectTheme(entry: ThemeEntry): void {
  emit("update:activeThemeId", entry.definition.id);
  if (!userPinnedBackdrop.value) {
    stageBackdrop.value = entry.definition.appearance;
  }
}

function setBackdrop(mode: StageBackdrop): void {
  userPinnedBackdrop.value = true;
  stageBackdrop.value = mode;
}

function handleGlobalKeydown(event: KeyboardEvent): void {
  if (props.captureMode) {
    return;
  }

  const target = event.target as HTMLElement | null;
  if (
    target &&
    (target.tagName === "INPUT" ||
      target.tagName === "TEXTAREA" ||
      target.tagName === "SELECT" ||
      target.isContentEditable)
  ) {
    return;
  }

  const canonical = keyboardEventToCanonicalKey(event);
  if (!canonical) {
    return;
  }

  // Match macOS CGEventTap flagsChanged: held modifiers emit once, not repeat.
  if (event.repeat && isModifierRawKey(canonical)) {
    return;
  }

  // Prevent scroll only while the user explicitly focused the desktop stage.
  if (
    stageFocused.value &&
    (canonical === "Space" ||
      canonical === "Up" ||
      canonical === "Down" ||
      canonical === "Left" ||
      canonical === "Right")
  ) {
    event.preventDefault();
  }

  cancelDemoPlayback();

  const last = rawEvents.value[rawEvents.value.length - 1];
  const startsFreshChord =
    isModifierRawKey(canonical) &&
    last !== undefined &&
    !isModifierRawKey(last.raw);

  pushRawStroke(canonical, startsFreshChord);
}

onMounted(() => {
  window.addEventListener("keydown", handleGlobalKeydown);
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", handleGlobalKeydown);
  cancelDemoPlayback();
  if (flashTimer !== null) {
    window.clearTimeout(flashTimer);
  }
});
</script>

<template>
  <section
    id="playground"
    class="workbench"
    :class="{ 'workbench--capture': captureMode }"
    aria-label="Interactive Keytastrophe HUD playground and theme switcher"
  >
    <!-- Desktop Studio Stage -->
    <div
      class="stage"
      :class="[
        `stage--${stageBackdrop}`,
        { 'stage--focused': stageFocused },
      ]"
      tabindex="0"
      aria-label="Interactive desktop preview stage. Press any keys on your keyboard to test the live HUD."
      @focus="stageFocused = true"
      @blur="stageFocused = false"
    >
      <div class="stage-wallpaper" aria-hidden="true" />

      <!-- Authentic macOS menu bar strip -->
      <div class="stage-menubar">
        <div class="stage-status">
          <span
            class="capture-dot"
            :class="{ 'capture-dot--active': lastKeyFlash }"
            aria-hidden="true"
          />
          <span class="stage-status-label">
            {{
              stageFocused
                ? "Stage focused — type any key or shortcut"
                : "Live capture ready — press keys on your keyboard"
            }}
          </span>
        </div>

        <div class="stage-menubar-actions">
          <div
            class="wallpaper-switch"
            role="group"
            aria-label="Stage wallpaper brightness"
          >
            <button
              type="button"
              class="mini-seg-btn"
              :class="{ 'mini-seg-btn--active': stageBackdrop === 'dark' }"
              :aria-pressed="stageBackdrop === 'dark'"
              @click.stop="setBackdrop('dark')"
            >
              Dark wallpaper
            </button>
            <button
              type="button"
              class="mini-seg-btn"
              :class="{ 'mini-seg-btn--active': stageBackdrop === 'light' }"
              :aria-pressed="stageBackdrop === 'light'"
              @click.stop="setBackdrop('light')"
            >
              Light wallpaper
            </button>
          </div>

          <button
            type="button"
            class="stage-clear-btn"
            :disabled="rawEvents.length === 0"
            @click.stop="clearHud"
          >
            Clear
          </button>
        </div>
      </div>

      <!-- Floating HUD Canvas -->
      <div class="stage-hud-wrap">
        <LiveHudBar
          :theme="activeThemeEntry.resolved"
          :keycaps="displayKeycaps"
          :hud-size="hudSize"
          :static-render="captureMode"
          @clear="clearHud"
        />
      </div>

      <!-- Curated Shortcut Triggers -->
      <div class="shortcut-rail" aria-label="Curated shortcut demos">
        <button
          v-for="shortcut in CURATED_SHORTCUTS"
          :key="shortcut.id"
          type="button"
          class="shortcut-btn"
          :title="shortcut.title"
          @click.stop="playShortcut(shortcut)"
        >
          <span class="shortcut-chords">
            <span
              v-for="(chord, cIdx) in shortcut.tokens"
              :key="cIdx"
              class="shortcut-chord"
            >
              <kbd
                v-for="tok in chord"
                :key="`${cIdx}-${tok}`"
                class="shortcut-tok"
                >{{ tok }}</kbd
              >
            </span>
          </span>
          <span class="shortcut-caption">{{ shortcut.caption }}</span>
        </button>
      </div>
    </div>

    <!-- Unified Control Deck -->
    <div class="control-deck">
      <div class="control-group">
        <span class="control-label">HUD size</span>
        <div class="segmented" role="group" aria-label="HUD size">
          <button
            v-for="opt in sizeOptions"
            :key="opt.value"
            type="button"
            class="seg-btn"
            :class="{ 'seg-btn--active': hudSize === opt.value }"
            :aria-pressed="hudSize === opt.value"
            @click="hudSize = opt.value"
          >
            {{ opt.label }}
          </button>
        </div>
      </div>

      <div class="control-group">
        <span class="control-label">Keycap labels</span>
        <div class="segmented" role="group" aria-label="Keycap label style">
          <button
            v-for="opt in labelOptions"
            :key="opt.value"
            type="button"
            class="seg-btn"
            :class="{ 'seg-btn--active': labelStyle === opt.value }"
            :aria-pressed="labelStyle === opt.value"
            @click="labelStyle = opt.value"
          >
            {{ opt.label }}
          </button>
        </div>
      </div>

      <div class="control-group">
        <label class="toggle-control">
          <span class="control-label">Repeat collapse</span>
          <button
            type="button"
            role="switch"
            class="switch-btn"
            :class="{ 'switch-btn--on': collapseRepeats }"
            :aria-checked="collapseRepeats"
            aria-label="Toggle repeat key collapse badges"
            @click="collapseRepeats = !collapseRepeats"
          >
            <span class="switch-thumb" aria-hidden="true" />
          </button>
        </label>
      </div>

      <div class="control-identity">
        <span class="active-theme-title">{{ activeThemeEntry.definition.name }}</span>
        <span class="active-theme-meta">
          {{ surfaceModeLabel(activeThemeEntry.resolved.hud.surfaceMode) }}
        </span>
        <button
          v-if="pairedThemeEntry"
          type="button"
          class="pair-switch-btn"
          :title="`Switch to paired ${pairedThemeEntry.definition.appearance} theme`"
          @click="selectTheme(pairedThemeEntry)"
        >
          Pair: {{ pairedThemeEntry.definition.appearance === "light" ? "Light" : "Dark" }}
        </button>
      </div>
    </div>

    <!-- 20-Theme Switcher Gallery -->
    <div id="themes" class="gallery-panel">
      <div class="gallery-header">
        <div>
          <h2 class="gallery-heading">20 built-in themes</h2>
          <p class="gallery-sub">
            Rendered live from the same JSON definitions that ship inside the macOS app.
          </p>
        </div>

        <div class="segmented" role="group" aria-label="Filter themes by appearance or surface">
          <button
            v-for="tab in filterTabs"
            :key="tab.value"
            type="button"
            class="seg-btn"
            :class="{ 'seg-btn--active': themeFilter === tab.value }"
            :aria-pressed="themeFilter === tab.value"
            @click="themeFilter = tab.value"
          >
            <span>{{ tab.label }}</span>
            <span class="seg-count">{{ tab.count }}</span>
          </button>
        </div>
      </div>

      <div class="theme-grid" role="listbox" aria-label="Built-in Keytastrophe themes">
        <button
          v-for="entry in filteredThemes"
          :key="entry.definition.id"
          type="button"
          role="option"
          class="theme-card"
          :class="{
            'theme-card--active': entry.definition.id === activeThemeEntry.definition.id,
          }"
          :aria-selected="entry.definition.id === activeThemeEntry.definition.id"
          :data-theme-id="entry.definition.id"
          @click="selectTheme(entry)"
        >
          <!-- Real swatch preview using themeToCssVars -->
          <div
            class="swatch-stage"
            :class="`swatch-stage--${entry.definition.appearance}`"
            :style="themeToCssVars(entry.resolved)"
            aria-hidden="true"
          >
            <div
              class="swatch-hud"
              :data-surface="entry.resolved.hud.surfaceMode"
              :data-appearance="entry.definition.appearance"
            >
              <span class="swatch-cap swatch-cap--mod">⌘</span>
              <span class="swatch-cap swatch-cap--mod">⇧</span>
              <span class="swatch-cap swatch-cap--char">K</span>
              <span class="swatch-cap swatch-cap--act">↩</span>
            </div>
          </div>

          <div class="theme-card-foot">
            <div class="theme-card-text">
              <span class="theme-card-name">{{ entry.definition.name }}</span>
              <span class="theme-card-type">
                {{
                  entry.resolved.hud.surfaceMode === "native-glass"
                    ? "Liquid Glass"
                    : entry.definition.appearance === "dark"
                      ? "Dark"
                      : "Light"
                }}
              </span>
            </div>

            <div class="palette-dots" aria-hidden="true">
              <span
                class="palette-dot"
                :style="{ background: entry.definition.palette.bg }"
              />
              <span
                class="palette-dot"
                :style="{ background: entry.definition.palette.accent }"
              />
              <span
                class="palette-dot"
                :style="{ background: entry.definition.palette.accentSecondary }"
              />
            </div>
          </div>
        </button>
      </div>
    </div>
  </section>
</template>

<style scoped>
.workbench {
  border: 1px solid var(--surface-hairline);
  border-radius: 18px;
  background: var(--surface-elevated);
  overflow: hidden;
  box-shadow:
    0 24px 64px rgba(0, 0, 0, 0.42),
    inset 0 1px 0 rgba(255, 255, 255, 0.06);
}

/* ── Desktop Stage ──────────────────────────────────────────────────────── */

.stage {
  position: relative;
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  min-height: 332px;
  padding: 14px 20px 20px;
  overflow: hidden;
  isolation: isolate;
  outline: none;
}

.stage--focused {
  box-shadow: inset 0 0 0 1.5px rgba(56, 189, 248, 0.52);
}

.stage-wallpaper {
  position: absolute;
  inset: 0;
  z-index: -1;
  transition: opacity 220ms ease;
}

.stage--dark .stage-wallpaper {
  background:
    radial-gradient(ellipse 68% 66% at 18% 24%, rgba(56, 189, 248, 0.25), transparent 62%),
    radial-gradient(ellipse 56% 62% at 84% 28%, rgba(245, 158, 11, 0.16), transparent 60%),
    radial-gradient(ellipse 62% 58% at 58% 92%, rgba(99, 102, 241, 0.26), transparent 58%),
    linear-gradient(150deg, #0b0e17 0%, #121726 52%, #0e131e 100%);
}

.stage--dark .stage-wallpaper::after {
  position: absolute;
  inset: 0;
  background-image: radial-gradient(rgba(255, 255, 255, 0.09) 1px, transparent 1px);
  background-size: 20px 20px;
  mask-image: linear-gradient(180deg, rgba(0, 0, 0, 0.65), rgba(0, 0, 0, 0.2));
  content: "";
}

.stage--light .stage-wallpaper {
  background:
    radial-gradient(ellipse 64% 64% at 16% 20%, rgba(96, 165, 250, 0.42), transparent 62%),
    radial-gradient(ellipse 58% 58% at 86% 24%, rgba(251, 191, 36, 0.26), transparent 58%),
    radial-gradient(ellipse 64% 58% at 52% 94%, rgba(167, 139, 250, 0.28), transparent 58%),
    linear-gradient(150deg, #e7edf7 0%, #f4f6fb 54%, #e3eaf5 100%);
}

.stage--light .stage-wallpaper::after {
  position: absolute;
  inset: 0;
  background-image: radial-gradient(rgba(15, 23, 42, 0.08) 1px, transparent 1px);
  background-size: 20px 20px;
  mask-image: linear-gradient(180deg, rgba(0, 0, 0, 0.55), rgba(0, 0, 0, 0.15));
  content: "";
}

/* Stage top bar */
.stage-menubar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}

.stage-status {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  font-size: 12.5px;
  font-weight: 500;
}

.stage--dark .stage-status {
  color: rgba(242, 244, 248, 0.8);
}

.stage--light .stage-status {
  color: rgba(15, 23, 42, 0.78);
}

.capture-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  background: #34d399;
  box-shadow: 0 0 0 3px rgba(52, 211, 153, 0.18);
  transition:
    transform 140ms var(--ease-out),
    background-color 140ms ease,
    box-shadow 140ms ease;
}

.capture-dot--active {
  background: var(--accent-cyan);
  box-shadow: 0 0 0 5px rgba(56, 189, 248, 0.28);
  transform: scale(1.18);
}

.stage-menubar-actions {
  display: flex;
  align-items: center;
  gap: 8px;
}

.wallpaper-switch {
  display: inline-flex;
  padding: 2px;
  border-radius: 8px;
  backdrop-filter: blur(12px);
}

.stage--dark .wallpaper-switch {
  background: rgba(11, 13, 19, 0.55);
  border: 1px solid rgba(255, 255, 255, 0.11);
}

.stage--light .wallpaper-switch {
  background: rgba(255, 255, 255, 0.65);
  border: 1px solid rgba(15, 23, 42, 0.1);
}

.mini-seg-btn {
  height: 24px;
  padding: 0 9px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  font-size: 11.5px;
  font-weight: 500;
  transition:
    background-color 140ms ease,
    color 140ms ease,
    transform 110ms var(--ease-out);
}

.stage--dark .mini-seg-btn {
  color: rgba(255, 255, 255, 0.68);
}

.stage--dark .mini-seg-btn--active {
  background: rgba(255, 255, 255, 0.16);
  color: #ffffff;
}

.stage--light .mini-seg-btn {
  color: rgba(15, 23, 42, 0.62);
}

.stage--light .mini-seg-btn--active {
  background: #ffffff;
  color: #0f172a;
  box-shadow: 0 1px 2px rgba(15, 23, 42, 0.12);
}

.mini-seg-btn:active,
.stage-clear-btn:active {
  transform: scale(0.97);
}

.stage-clear-btn {
  height: 28px;
  padding: 0 10px;
  border-radius: 8px;
  font-size: 11.5px;
  font-weight: 500;
  transition:
    background-color 140ms ease,
    opacity 140ms ease,
    transform 110ms var(--ease-out);
}

.stage--dark .stage-clear-btn {
  background: rgba(11, 13, 19, 0.55);
  border: 1px solid rgba(255, 255, 255, 0.11);
  color: rgba(255, 255, 255, 0.84);
}

.stage--light .stage-clear-btn {
  background: rgba(255, 255, 255, 0.72);
  border: 1px solid rgba(15, 23, 42, 0.11);
  color: rgba(15, 23, 42, 0.82);
}

.stage-clear-btn:disabled {
  opacity: 0.42;
  cursor: default;
}

@media (hover: hover) and (pointer: fine) {
  .stage--dark .stage-clear-btn:not(:disabled):hover {
    background: rgba(255, 255, 255, 0.16);
  }

  .stage--light .stage-clear-btn:not(:disabled):hover {
    background: #ffffff;
  }
}

/* HUD Center */
.stage-hud-wrap {
  display: flex;
  align-items: center;
  justify-content: center;
  min-height: 146px;
  padding-block: 24px 18px;
}

/* Curated Shortcut Buttons */
.shortcut-rail {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: center;
  gap: 8px;
}

.shortcut-btn {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  height: 34px;
  padding: 0 11px;
  border-radius: 10px;
  backdrop-filter: blur(12px);
  font-size: 12px;
  font-weight: 500;
  transition:
    background-color 140ms ease,
    border-color 140ms ease,
    transform 120ms var(--ease-out);
}

.stage--dark .shortcut-btn {
  background: rgba(15, 18, 28, 0.62);
  border: 1px solid rgba(255, 255, 255, 0.12);
  color: rgba(242, 244, 248, 0.88);
}

.stage--light .shortcut-btn {
  background: rgba(255, 255, 255, 0.78);
  border: 1px solid rgba(15, 23, 42, 0.12);
  color: rgba(15, 23, 42, 0.86);
  box-shadow: 0 1px 3px rgba(15, 23, 42, 0.06);
}

@media (hover: hover) and (pointer: fine) {
  .stage--dark .shortcut-btn:hover {
    background: rgba(28, 33, 48, 0.86);
    border-color: rgba(56, 189, 248, 0.4);
  }

  .stage--light .shortcut-btn:hover {
    background: #ffffff;
    border-color: rgba(14, 116, 144, 0.35);
  }
}

.shortcut-btn:active {
  transform: scale(0.97);
}

.shortcut-chords {
  display: inline-flex;
  align-items: center;
  gap: 7px;
}

.shortcut-chord {
  display: inline-flex;
  align-items: center;
  gap: 2.5px;
}

.shortcut-tok {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 20px;
  height: 20px;
  padding-inline: 5px;
  border-radius: 5px;
  font-size: 11.5px;
  font-weight: 600;
  line-height: 1;
}

.stage--dark .shortcut-tok {
  background: rgba(255, 255, 255, 0.11);
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.12);
  color: #ffffff;
}

.stage--light .shortcut-tok {
  background: rgba(15, 23, 42, 0.07);
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.9);
  color: #0f172a;
}

.shortcut-caption {
  font-size: 11.5px;
  opacity: 0.72;
}

/* ── Unified Control Deck ───────────────────────────────────────────────── */

.control-deck {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 14px 20px;
  padding: 14px 20px;
  border-top: 1px solid var(--surface-hairline);
  border-bottom: 1px solid var(--surface-hairline);
  background: var(--surface-recessed);
}

.control-group {
  display: inline-flex;
  align-items: center;
  gap: 10px;
}

.control-label {
  font-size: 12.5px;
  font-weight: 500;
  color: var(--ink-secondary);
}

.segmented {
  display: inline-flex;
  padding: 2.5px;
  border: 1px solid var(--surface-hairline);
  border-radius: 9px;
  background: rgba(255, 255, 255, 0.03);
}

.seg-btn {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 27px;
  padding: 0 10px;
  border: 0;
  border-radius: 6.5px;
  background: transparent;
  color: var(--ink-secondary);
  font-size: 12.5px;
  font-weight: 500;
  transition:
    background-color 140ms ease,
    color 140ms ease,
    transform 110ms var(--ease-out);
}

@media (hover: hover) and (pointer: fine) {
  .seg-btn:not(.seg-btn--active):hover {
    color: var(--ink-primary);
  }
}

.seg-btn--active {
  background: rgba(255, 255, 255, 0.11);
  color: var(--ink-primary);
  box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.08);
}

.seg-btn:active {
  transform: scale(0.97);
}

.seg-count {
  font-size: 11px;
  font-variant-numeric: tabular-nums;
  opacity: 0.65;
}

/* Switch toggle */
.toggle-control {
  display: inline-flex;
  align-items: center;
  gap: 10px;
  cursor: pointer;
}

.switch-btn {
  position: relative;
  width: 38px;
  height: 22px;
  padding: 0;
  border: 1px solid var(--surface-hairline-strong);
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.1);
  transition:
    background-color 160ms var(--ease-out),
    border-color 160ms ease;
}

.switch-btn--on {
  background: var(--accent-cyan);
  border-color: transparent;
}

.switch-thumb {
  position: absolute;
  top: 2px;
  left: 2px;
  width: 16px;
  height: 16px;
  border-radius: 50%;
  background: #ffffff;
  box-shadow: 0 1px 3px rgba(0, 0, 0, 0.3);
  transition: transform 170ms var(--ease-out);
}

.switch-btn--on .switch-thumb {
  transform: translateX(16px);
}

.control-identity {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  margin-left: auto;
}

.active-theme-title {
  font-size: 13px;
  font-weight: 600;
  color: var(--ink-primary);
}

.active-theme-meta {
  padding: 2px 8px;
  border-radius: 999px;
  border: 1px solid var(--surface-hairline);
  background: rgba(255, 255, 255, 0.04);
  color: var(--ink-secondary);
  font-size: 11px;
  font-weight: 500;
}

.pair-switch-btn {
  height: 24px;
  padding: 0 9px;
  border: 1px solid var(--accent-cyan-border);
  border-radius: 999px;
  background: var(--accent-cyan-soft);
  color: #bae6fd;
  font-size: 11px;
  font-weight: 500;
  transition:
    background-color 140ms ease,
    transform 110ms var(--ease-out);
}

.pair-switch-btn:active {
  transform: scale(0.97);
}

@media (hover: hover) and (pointer: fine) {
  .pair-switch-btn:hover {
    background: rgba(56, 189, 248, 0.22);
  }
}

/* ── 20-Theme Gallery ───────────────────────────────────────────────────── */

.gallery-panel {
  padding: 20px;
}

.gallery-header {
  display: flex;
  flex-wrap: wrap;
  align-items: flex-end;
  justify-content: space-between;
  gap: 14px;
  margin-bottom: 16px;
}

.gallery-heading {
  margin: 0;
  font-size: 17px;
  font-weight: 600;
  letter-spacing: -0.02em;
  color: var(--ink-primary);
}

.gallery-sub {
  margin: 3px 0 0;
  font-size: 13px;
  color: var(--ink-secondary);
}

.theme-grid {
  display: grid;
  grid-template-columns: repeat(5, minmax(0, 1fr));
  gap: 10px;
}

.theme-card {
  display: flex;
  flex-direction: column;
  padding: 7px;
  border: 1px solid var(--surface-hairline);
  border-radius: 12px;
  background: rgba(255, 255, 255, 0.02);
  text-align: left;
  transition:
    border-color 150ms ease,
    background-color 150ms ease,
    transform 120ms var(--ease-out);
}

@media (hover: hover) and (pointer: fine) {
  .theme-card:hover {
    border-color: var(--surface-hairline-strong);
    background: rgba(255, 255, 255, 0.045);
  }
}

.theme-card:active {
  transform: scale(0.98);
}

.theme-card--active {
  border-color: var(--accent-cyan);
  background: rgba(56, 189, 248, 0.08);
  box-shadow: 0 0 0 1px rgba(56, 189, 248, 0.25);
}

.swatch-stage {
  display: flex;
  align-items: center;
  justify-content: center;
  height: 62px;
  padding: 8px;
  border-radius: 8px;
  overflow: hidden;
}

.swatch-stage--dark {
  background:
    radial-gradient(circle at 22% 24%, rgba(56, 189, 248, 0.28), transparent 60%),
    radial-gradient(circle at 80% 78%, rgba(129, 140, 248, 0.26), transparent 60%),
    linear-gradient(145deg, #0d111a 0%, #161b2a 100%);
}

.swatch-stage--light {
  background:
    radial-gradient(circle at 22% 24%, rgba(96, 165, 250, 0.36), transparent 62%),
    radial-gradient(circle at 80% 78%, rgba(244, 184, 218, 0.34), transparent 62%),
    linear-gradient(145deg, #e7edf8 0%, #f5f7fc 100%);
}

.swatch-hud {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 5px 7px;
  border-radius: 10px;
  box-shadow:
    inset 0 0 0 1px var(--st-hud-border),
    inset 0 1px 0 var(--st-hud-highlight),
    0 4px 12px rgba(0, 0, 0, 0.22);
}

.swatch-hud[data-surface="native-glass"][data-appearance="dark"] {
  background: rgba(30, 32, 40, 0.56);
  backdrop-filter: blur(10px) saturate(180%);
}

.swatch-hud[data-surface="native-glass"][data-appearance="light"] {
  background: rgba(252, 253, 255, 0.68);
  backdrop-filter: blur(10px) saturate(180%);
}

.swatch-hud[data-surface="translucent"],
.swatch-hud[data-surface="solid"] {
  background: var(--st-hud-bg);
}

.swatch-cap {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 22px;
  height: 22px;
  padding-inline: 4px;
  border-radius: 5.5px;
  font-size: 11px;
  font-weight: 600;
  line-height: 1;
}

.swatch-cap--mod {
  background: var(--st-key-mod-bg);
  color: var(--st-key-mod-fg);
  box-shadow: inset 0 0 0 0.75px var(--st-key-mod-border);
}

.swatch-cap--char {
  background: var(--st-key-bg);
  color: var(--st-key-fg);
  box-shadow: inset 0 0 0 0.75px var(--st-key-border);
}

.swatch-cap--act {
  background: var(--st-key-act-bg);
  color: var(--st-key-act-fg);
  box-shadow: inset 0 0 0 0.75px var(--st-key-act-border);
}

.theme-card-foot {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 8px 3px 2px;
}

.theme-card-text {
  display: flex;
  flex-direction: column;
  min-width: 0;
}

.theme-card-name {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 12.5px;
  font-weight: 600;
  color: var(--ink-primary);
}

.theme-card-type {
  font-size: 11px;
  color: var(--ink-tertiary);
}

.palette-dots {
  display: inline-flex;
  flex: none;
  align-items: center;
  gap: 3px;
}

.palette-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  box-shadow: inset 0 0 0 0.75px rgba(255, 255, 255, 0.22);
}

/* Capture mode tweaks for razor-sharp screenshot framing */
.workbench--capture .stage {
  min-height: 256px;
}

.workbench--capture .stage-hud-wrap {
  min-height: 114px;
  padding-block: 14px 12px;
}

.workbench--capture .gallery-panel {
  padding: 16px 18px 18px;
}

@media (max-width: 1080px) {
  .theme-grid {
    grid-template-columns: repeat(4, minmax(0, 1fr));
  }
}

@media (max-width: 820px) {
  .theme-grid {
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }

  .control-identity {
    margin-left: 0;
  }
}

@media (max-width: 560px) {
  .stage {
    padding: 12px 14px 16px;
  }

  .control-deck {
    padding: 12px 14px;
  }

  .gallery-panel {
    padding: 16px 14px;
  }

  .theme-grid {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }

  .shortcut-caption {
    display: none;
  }
}
</style>
