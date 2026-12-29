<script setup lang="ts">
import { computed, ref } from "vue";
import type {
  HudSize,
  KeyLabelStyle,
  PlatformName,
} from "../composables/useSettings";
import { themeToCssVars } from "../themes/applyTheme";
import type { ResolvedTheme } from "../themes/schema";

interface Props {
  theme: ResolvedTheme;
  hudSize?: HudSize;
  hudOpacity?: number;
  keyCount?: number;
  keyLabelStyle?: KeyLabelStyle;
  collapseRepeats?: boolean;
  showModifiers?: boolean;
  platform?: PlatformName;
  compact?: boolean;
  staleNotice?: string | null;
}

const props = withDefaults(defineProps<Props>(), {
  hudSize: "medium",
  hudOpacity: 1,
  keyCount: 5,
  keyLabelStyle: "auto",
  collapseRepeats: true,
  showModifiers: true,
  compact: false,
  staleNotice: null,
});

type KeyCategory = "modifier" | "char" | "action" | "function";

interface SampleKey {
  id: string;
  canonical: string;
  category: KeyCategory;
  repeat?: number;
}

interface SampleCombo {
  name: string;
  keys: readonly SampleKey[];
}

const SAMPLE_COMBOS: readonly SampleCombo[] = [
  {
    name: "Command Palette",
    keys: [
      { id: "cmd", canonical: "Command", category: "modifier" },
      { id: "shift", canonical: "Shift", category: "modifier" },
      { id: "k", canonical: "K", category: "char" },
      { id: "ret", canonical: "Return", category: "action" },
      { id: "del", canonical: "Delete", category: "action", repeat: 3 },
    ],
  },
  {
    name: "Terminal Interrupt",
    keys: [
      { id: "ctrl", canonical: "Control", category: "modifier" },
      { id: "c", canonical: "C", category: "char" },
      { id: "del2", canonical: "Delete", category: "action", repeat: 3 },
    ],
  },
  {
    name: "Window Switch",
    keys: [
      { id: "opt", canonical: "Option", category: "modifier" },
      { id: "tab", canonical: "Tab", category: "action" },
      { id: "f12", canonical: "F12", category: "function" },
      { id: "esc", canonical: "Escape", category: "action" },
    ],
  },
];

const comboIndex = ref(0);

function cycleCombo() {
  comboIndex.value = (comboIndex.value + 1) % SAMPLE_COMBOS.length;
}

const resolvedPlatform = computed<PlatformName>(() => {
  if (props.platform) {
    return props.platform;
  }
  if (typeof document !== "undefined") {
    const attr = document.documentElement.dataset.platform;
    if (attr === "macos" || attr === "windows" || attr === "linux") {
      return attr;
    }
  }
  return "macos";
});

function formatSampleKey(
  canonical: string,
  style: KeyLabelStyle,
  platform: PlatformName,
): { text: string; kind: "symbol" | "word" } {
  const useSymbols =
    style === "symbols" || (style === "auto" && platform === "macos");

  switch (canonical) {
    case "Command":
      if (useSymbols) return { text: "⌘", kind: "symbol" };
      if (platform === "windows") return { text: "Win", kind: "word" };
      if (platform === "linux") return { text: "Super", kind: "word" };
      return { text: "Cmd", kind: "word" };
    case "Shift":
      return useSymbols
        ? { text: "⇧", kind: "symbol" }
        : { text: "Shift", kind: "word" };
    case "Control":
      return useSymbols
        ? { text: "⌃", kind: "symbol" }
        : { text: "Ctrl", kind: "word" };
    case "Option":
      if (useSymbols) return { text: "⌥", kind: "symbol" };
      return { text: platform === "macos" ? "Opt" : "Alt", kind: "word" };
    case "Return":
      return useSymbols
        ? { text: "↩", kind: "symbol" }
        : { text: "Enter", kind: "word" };
    case "Delete":
      return useSymbols
        ? { text: "⌫", kind: "symbol" }
        : { text: "Bksp", kind: "word" };
    case "Tab":
      return useSymbols
        ? { text: "⇥", kind: "symbol" }
        : { text: "Tab", kind: "word" };
    case "Escape":
      return useSymbols
        ? { text: "⎋", kind: "symbol" }
        : { text: "Esc", kind: "word" };
    default:
      return {
        text: canonical,
        kind: [...canonical].length === 1 ? "symbol" : "word",
      };
  }
}

interface RenderedKeycap {
  uid: string;
  text: string;
  kind: "symbol" | "word";
  category: KeyCategory;
  count: number;
  age: number;
  isLatest: boolean;
}

const activeCombo = computed(() => SAMPLE_COMBOS[comboIndex.value] ?? SAMPLE_COMBOS[0]);

const renderedKeys = computed<RenderedKeycap[]>(() => {
  const filtered = props.showModifiers
    ? activeCombo.value.keys
    : activeCombo.value.keys.filter((k) => k.category !== "modifier");

  const expanded: { uid: string; canonical: string; category: KeyCategory; count: number }[] = [];

  for (const item of filtered) {
    const repeat = item.repeat ?? 1;
    if (repeat > 1 && !props.collapseRepeats) {
      for (let i = 0; i < repeat; i += 1) {
        expanded.push({
          uid: `${comboIndex.value}-${item.id}-${i}`,
          canonical: item.canonical,
          category: item.category,
          count: 1,
        });
      }
    } else {
      expanded.push({
        uid: `${comboIndex.value}-${item.id}`,
        canonical: item.canonical,
        category: item.category,
        count: repeat,
      });
    }
  }

  const maxSlots = Math.max(3, Math.min(10, Math.round(props.keyCount)));
  const visible = expanded.slice(-maxSlots);
  const total = visible.length;

  return visible.map((item, idx) => {
    const formatted = formatSampleKey(
      item.canonical,
      props.keyLabelStyle,
      resolvedPlatform.value,
    );
    const age = total - 1 - idx;
    return {
      uid: item.uid,
      text: formatted.text,
      kind: formatted.kind,
      category: item.category,
      count: item.count,
      age,
      isLatest: age === 0,
    };
  });
});

const scopedCssVars = computed(() => themeToCssVars(props.theme));

const surfaceModeLabel = computed(() => {
  switch (props.theme.hud.surfaceMode) {
    case "native-glass":
      return "Liquid Glass";
    case "translucent":
      return "Translucent";
    case "solid":
      return "Solid";
  }
});

const clampedOpacity = computed(() =>
  Math.max(0.4, Math.min(1, props.hudOpacity)),
);
</script>

<template>
  <section
    class="preview-stage"
    :class="[
      `preview-stage--${theme.appearance}`,
      { 'preview-stage--compact': compact },
    ]"
    :style="scopedCssVars"
    aria-label="Live HUD preview"
  >
    <div class="preview-backdrop" aria-hidden="true" />

    <div class="preview-topbar">
      <div class="preview-identity">
        <span class="preview-theme-name">{{ theme.name }}</span>
        <span class="preview-chip">{{ surfaceModeLabel }}</span>
        <span class="preview-chip">
          {{ theme.appearance === "dark" ? "Dark" : "Light" }}
        </span>
        <span v-if="staleNotice" class="preview-chip preview-chip--warn">
          {{ staleNotice }}
        </span>
      </div>

      <button
        type="button"
        class="preview-cycle-btn"
        :title="`Cycle sample keystroke combo (${comboIndex + 1}/${SAMPLE_COMBOS.length}: ${activeCombo.name})`"
        @click="cycleCombo"
      >
        <svg viewBox="0 0 16 16" fill="none" aria-hidden="true">
          <path
            d="M13 8a5 5 0 0 1-8.8 3.25M3 8a5 5 0 0 1 8.8-3.25M11.8 2.75v2.2h-2.2M4.2 13.25v-2.2h2.2"
            stroke="currentColor"
            stroke-width="1.4"
            stroke-linecap="round"
            stroke-linejoin="round"
          />
        </svg>
        <span>Preview combo</span>
      </button>
    </div>

    <div class="preview-canvas">
      <div
        class="preview-hud"
        :data-surface="theme.hud.surfaceMode"
        :data-appearance="theme.appearance"
        :data-size="hudSize"
        :style="{ opacity: clampedOpacity }"
      >
        <span class="preview-hud-hide" aria-hidden="true">
          <svg viewBox="0 0 10 10" fill="none">
            <path
              d="M2.8 2.8l4.4 4.4M7.2 2.8l-4.4 4.4"
              stroke="currentColor"
              stroke-width="1.4"
              stroke-linecap="round"
            />
          </svg>
        </span>

        <TransitionGroup tag="div" name="preview-cap" class="preview-keys">
          <kbd
            v-for="cap in renderedKeys"
            :key="cap.uid"
            class="preview-keycap"
            :class="[
              `preview-keycap--${cap.kind}`,
              {
                'preview-keycap--modifier': cap.category === 'modifier',
                'preview-keycap--action': cap.category === 'action',
                'preview-keycap--latest': cap.isLatest,
              },
            ]"
            :style="{ '--age': cap.age }"
          >
            <span class="preview-keycap-label">{{ cap.text }}</span>
            <span v-if="cap.count > 1" class="preview-badge">
              ×{{ cap.count }}
            </span>
          </kbd>
        </TransitionGroup>
      </div>
    </div>
  </section>
</template>

<style scoped>
.preview-stage {
  --ease-out: cubic-bezier(0.23, 1, 0.32, 1);

  position: relative;
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  min-height: 158px;
  padding: 12px 14px 18px;
  border: 1px solid var(--st-ui-border);
  border-radius: 14px;
  overflow: hidden;
  isolation: isolate;
}

.preview-stage--compact {
  min-height: 124px;
  padding: 10px 12px 14px;
  border-radius: 12px;
}

/* Realistic ambient desktop wallpaper stage so native-glass, translucent,
   and solid surfaces all read authentically. */
.preview-backdrop {
  position: absolute;
  inset: 0;
  z-index: -1;
}

.preview-stage--dark .preview-backdrop {
  background:
    radial-gradient(circle at 18% 24%, rgba(92, 134, 255, 0.34), transparent 52%),
    radial-gradient(circle at 82% 76%, rgba(168, 96, 255, 0.28), transparent 54%),
    radial-gradient(circle at 54% 92%, rgba(45, 212, 191, 0.22), transparent 48%),
    linear-gradient(145deg, #0c101a 0%, #141826 52%, #101420 100%);
}

.preview-stage--dark .preview-backdrop::after {
  position: absolute;
  inset: 0;
  background-image: radial-gradient(rgba(255, 255, 255, 0.08) 1px, transparent 1px);
  background-size: 16px 16px;
  content: "";
}

.preview-stage--light .preview-backdrop {
  background:
    radial-gradient(circle at 16% 22%, rgba(125, 178, 255, 0.38), transparent 54%),
    radial-gradient(circle at 84% 26%, rgba(244, 188, 224, 0.36), transparent 52%),
    radial-gradient(circle at 55% 88%, rgba(154, 228, 216, 0.34), transparent 52%),
    linear-gradient(145deg, #e8eef8 0%, #f3f5fa 54%, #e5eaf3 100%);
}

.preview-stage--light .preview-backdrop::after {
  position: absolute;
  inset: 0;
  background-image: radial-gradient(rgba(15, 23, 42, 0.065) 1px, transparent 1px);
  background-size: 16px 16px;
  content: "";
}

/* ── Topbar ─────────────────────────────────────────────────────────── */

.preview-topbar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  min-height: 24px;
}

.preview-identity {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
  min-width: 0;
}

.preview-theme-name {
  font-size: 12px;
  font-weight: 600;
  letter-spacing: -0.01em;
}

.preview-stage--dark .preview-theme-name {
  color: rgba(255, 255, 255, 0.92);
}

.preview-stage--light .preview-theme-name {
  color: rgba(15, 23, 42, 0.88);
}

.preview-chip {
  display: inline-flex;
  align-items: center;
  height: 19px;
  padding: 0 7px;
  border-radius: 999px;
  font-size: 10.5px;
  font-weight: 500;
  line-height: 1;
}

.preview-stage--dark .preview-chip {
  background: rgba(255, 255, 255, 0.11);
  color: rgba(255, 255, 255, 0.78);
  border: 1px solid rgba(255, 255, 255, 0.1);
}

.preview-stage--light .preview-chip {
  background: rgba(15, 23, 42, 0.07);
  color: rgba(15, 23, 42, 0.72);
  border: 1px solid rgba(15, 23, 42, 0.08);
}

.preview-stage--dark .preview-chip.preview-chip--warn {
  background: rgba(217, 119, 6, 0.24);
  border-color: rgba(245, 158, 11, 0.45);
  color: #fde68a;
}

.preview-stage--light .preview-chip.preview-chip--warn {
  background: rgba(217, 119, 6, 0.16);
  border-color: rgba(217, 119, 6, 0.36);
  color: #92400e;
}

.preview-cycle-btn {
  display: inline-flex;
  flex: none;
  align-items: center;
  gap: 5px;
  height: 24px;
  padding: 0 9px;
  border-radius: 999px;
  font-size: 11px;
  font-weight: 500;
  line-height: 1;
  cursor: pointer;
  transition:
    background-color 140ms ease,
    border-color 140ms ease,
    transform 110ms var(--ease-out);
}

.preview-stage--dark .preview-cycle-btn {
  background: rgba(255, 255, 255, 0.12);
  border: 1px solid rgba(255, 255, 255, 0.16);
  color: rgba(255, 255, 255, 0.9);
}

.preview-stage--light .preview-cycle-btn {
  background: rgba(255, 255, 255, 0.72);
  border: 1px solid rgba(15, 23, 42, 0.12);
  color: rgba(15, 23, 42, 0.84);
}

@media (hover: hover) and (pointer: fine) {
  .preview-stage--dark .preview-cycle-btn:hover {
    background: rgba(255, 255, 255, 0.2);
  }

  .preview-stage--light .preview-cycle-btn:hover {
    background: rgba(255, 255, 255, 0.94);
  }
}

.preview-cycle-btn:active {
  transform: scale(0.96);
}

.preview-cycle-btn svg {
  width: 12px;
  height: 12px;
}

/* ── Floating Mini HUD ──────────────────────────────────────────────── */

.preview-canvas {
  display: flex;
  flex: 1;
  align-items: center;
  justify-content: center;
  padding-top: 12px;
}

.preview-stage--compact .preview-canvas {
  padding-top: 8px;
}

.preview-hud {
  --cap-size: 42px;
  --cap-gap: 7px;
  --cap-font: 17px;
  --cap-word-font: 11px;
  --hud-pad-x: 13px;
  --hud-h: 64px;

  position: relative;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-height: var(--hud-h);
  max-width: 100%;
  padding: 8px var(--hud-pad-x) 8px calc(var(--hud-pad-x) + 18px);
  border-radius: var(--st-hud-radius, 22px);
  font-family: var(--st-font-family);
  box-shadow:
    inset 0 0 0 1px var(--st-hud-border),
    inset 0 1px 0 var(--st-hud-highlight),
    var(--st-hud-shadow);
  transition:
    opacity 140ms ease,
    min-height 180ms var(--ease-out),
    padding 180ms var(--ease-out);
}

.preview-hud[data-size="compact"] {
  --cap-size: 34px;
  --cap-gap: 5px;
  --cap-font: 14.5px;
  --cap-word-font: 10px;
  --hud-pad-x: 10px;
  --hud-h: 52px;
}

.preview-hud[data-size="large"] {
  --cap-size: 50px;
  --cap-gap: 8px;
  --cap-font: 20px;
  --cap-word-font: 12px;
  --hud-pad-x: 15px;
  --hud-h: 74px;
}

.preview-hud[data-surface="native-glass"][data-appearance="dark"] {
  background: rgba(30, 30, 34, 0.54);
  backdrop-filter: blur(var(--st-hud-blur, 20px)) saturate(180%);
  -webkit-backdrop-filter: blur(var(--st-hud-blur, 20px)) saturate(180%);
}

.preview-hud[data-surface="native-glass"][data-appearance="light"] {
  background: rgba(248, 248, 252, 0.64);
  backdrop-filter: blur(var(--st-hud-blur, 20px)) saturate(180%);
  -webkit-backdrop-filter: blur(var(--st-hud-blur, 20px)) saturate(180%);
}

.preview-hud[data-surface="translucent"] {
  background: var(--st-hud-bg);
  backdrop-filter: blur(var(--st-hud-blur, 18px));
  -webkit-backdrop-filter: blur(var(--st-hud-blur, 18px));
}

.preview-hud[data-surface="solid"] {
  background: var(--st-hud-bg);
}

.preview-hud-hide {
  position: absolute;
  top: 8px;
  left: 8px;
  display: grid;
  place-items: center;
  width: 15px;
  height: 15px;
  border-radius: 50%;
  background: var(--st-hud-control-bg);
  color: var(--st-hud-control-fg);
  box-shadow: inset 0 0 0 0.5px var(--st-hud-control-border);
  opacity: 0.78;
}

.preview-hud-hide svg {
  width: 8px;
  height: 8px;
}

.preview-keys {
  display: inline-flex;
  align-items: center;
  gap: var(--cap-gap);
  padding: 2px 4px 2px 0;
}

.preview-keycap {
  position: relative;
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  min-width: var(--cap-size);
  height: var(--cap-size);
  padding-inline: 10px;
  border-radius: var(--st-key-radius, 11px);
  background: var(--st-key-bg);
  color: var(--st-key-fg);
  font-family: var(--st-font-family);
  font-size: var(--cap-font);
  font-weight: var(--st-key-weight, 500);
  line-height: 1;
  box-shadow:
    inset 0 0 0 0.75px var(--st-key-border),
    inset 0 1px 0 var(--st-key-highlight),
    var(--st-key-shadow);
  opacity: max(
    var(--st-hud-age-min-opacity, 0.36),
    calc(1 - var(--age, 0) * var(--st-hud-age-fade-step, 0.11))
  );
  transition:
    opacity 180ms var(--ease-out),
    transform 180ms var(--ease-out),
    min-width 180ms var(--ease-out),
    height 180ms var(--ease-out);
}

.preview-keycap--word {
  font-size: var(--cap-word-font);
  letter-spacing: var(--st-key-word-spacing, 0.01em);
}

.preview-keycap--modifier {
  background: var(--st-key-mod-bg);
  color: var(--st-key-mod-fg);
  box-shadow:
    inset 0 0 0 0.75px var(--st-key-mod-border),
    inset 0 1px 0 var(--st-key-mod-highlight),
    var(--st-key-mod-shadow);
}

.preview-keycap--action {
  background: var(--st-key-act-bg);
  color: var(--st-key-act-fg);
  box-shadow:
    inset 0 0 0 0.75px var(--st-key-act-border),
    inset 0 1px 0 var(--st-key-act-highlight),
    var(--st-key-act-shadow);
}

.preview-keycap--latest {
  box-shadow:
    inset 0 0 0 1px var(--st-key-latest-border),
    inset 0 1px 0 var(--st-key-highlight),
    var(--st-key-latest-glow),
    var(--st-key-shadow);
}

.preview-keycap--modifier.preview-keycap--latest {
  box-shadow:
    inset 0 0 0 1px var(--st-key-latest-border),
    inset 0 1px 0 var(--st-key-mod-highlight),
    var(--st-key-latest-glow),
    var(--st-key-mod-shadow);
}

.preview-keycap--action.preview-keycap--latest {
  box-shadow:
    inset 0 0 0 1px var(--st-key-latest-border),
    inset 0 1px 0 var(--st-key-act-highlight),
    var(--st-key-latest-glow),
    var(--st-key-act-shadow);
}

.preview-keycap-label {
  white-space: nowrap;
}

.preview-badge {
  position: absolute;
  top: -6px;
  right: -6px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 19px;
  height: 17px;
  padding: 0 4.5px;
  border: 1px solid var(--st-key-badge-border);
  border-radius: 999px;
  background: var(--st-key-badge-bg);
  color: var(--st-key-badge-fg);
  font-size: 10px;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
  line-height: 1;
  box-shadow: 0 1px 4px rgba(0, 0, 0, 0.28);
}

.preview-cap-enter-active,
.preview-cap-leave-active {
  transition:
    opacity 160ms var(--ease-out),
    transform 160ms var(--ease-out);
}

.preview-cap-enter-from {
  opacity: 0;
  transform: translateY(4px) scale(0.92);
}

.preview-cap-leave-to {
  opacity: 0;
  transform: scale(0.92);
}
</style>
