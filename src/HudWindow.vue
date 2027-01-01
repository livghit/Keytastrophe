<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useKeystrokeStream } from "./composables/useKeystrokeStream";
import {
  DEFAULT_SETTINGS,
  settingsCommands,
  useSettingsState,
  type HudSize,
  type KeyLabelStyle,
} from "./composables/useSettings";
import { useTheme } from "./composables/useTheme";
import { formatChord, formatKey, type Platform } from "./keycaps";

const { settings } = useSettingsState();
useTheme({ settings, syncNativeSurface: true });

const platform: Platform =
  document.documentElement.dataset.platform === "windows"
    ? "windows"
    : document.documentElement.dataset.platform === "linux"
      ? "linux"
      : "macos";

const paused = computed(() => settings.value?.paused ?? DEFAULT_SETTINGS.paused);
const maxKeys = computed(
  () => settings.value?.keyCount ?? DEFAULT_SETTINGS.keyCount,
);
const hudSize = computed<HudSize>(
  () => settings.value?.hudSize ?? DEFAULT_SETTINGS.hudSize,
);
const hudOpacity = computed(() => {
  const raw = settings.value?.hudOpacity ?? DEFAULT_SETTINGS.hudOpacity;
  return Math.min(1, Math.max(0.4, raw));
});
const clickThrough = computed(
  () => settings.value?.clickThrough ?? DEFAULT_SETTINGS.clickThrough,
);
const autoHideMs = computed(
  () => settings.value?.autoHideMs ?? DEFAULT_SETTINGS.autoHideMs,
);
const collapseRepeats = computed(
  () => settings.value?.collapseRepeats ?? DEFAULT_SETTINGS.collapseRepeats,
);
const showModifiers = computed(
  () => settings.value?.showModifiers ?? DEFAULT_SETTINGS.showModifiers,
);
const keyLabelStyle = computed<KeyLabelStyle>(
  () => settings.value?.keyLabelStyle ?? DEFAULT_SETTINGS.keyLabelStyle,
);
const uppercaseLetters = computed(
  () => settings.value?.uppercaseLetters ?? DEFAULT_SETTINGS.uppercaseLetters,
);
const chordGrouping = computed(
  () => settings.value?.chordGrouping ?? DEFAULT_SETTINGS.chordGrouping,
);

const { keys, status, error, secureInputActive, clear, retry } =
  useKeystrokeStream({
    maxKeys,
    autoHideMs,
    collapseRepeats,
    showModifiers,
    chordGrouping,
  });

const effectiveClickThrough = computed(
  () => clickThrough.value && status.value !== "error",
);

const retrying = ref(false);

// Pausing wipes what's on screen, so nothing typed before stays visible.
watch(paused, (isPaused) => {
  if (isPaused) {
    clear();
  }
});

const keycaps = computed(() => {
  const total = keys.value.length;
  const formatOptions = {
    platform,
    labelStyle: keyLabelStyle.value,
    uppercaseLetters: uppercaseLetters.value,
  };

  return keys.value.map((key, index) => {
    const age = total - 1 - index;

    if (key.modifiers.length > 0) {
      const chord = formatChord(key.raw, key.modifiers, formatOptions);
      const spokenLabel =
        key.count > 1
          ? `${chord.ariaLabel}, ${key.count} times`
          : chord.ariaLabel;

      return {
        id: key.id,
        raw: key.raw,
        count: key.count,
        pulse: key.pulse,
        age,
        isChord: true,
        chordModifiers: chord.modifiers,
        chordSeparator: chord.separator,
        label: chord.main.label,
        kind: chord.isWordLike ? ("word" as const) : ("symbol" as const),
        category: chord.main.category,
        wide: false,
        spokenLabel,
      };
    }

    const formatted = formatKey(key.raw, formatOptions);
    const spokenLabel =
      key.count > 1
        ? `${formatted.ariaLabel}, ${key.count} times`
        : formatted.ariaLabel;

    return {
      id: key.id,
      raw: key.raw,
      count: key.count,
      pulse: key.pulse,
      age,
      isChord: false,
      chordModifiers: [],
      chordSeparator: "",
      label: formatted.label,
      kind: formatted.kind,
      category: formatted.category,
      wide: (key.raw === "Space" || key.raw === " ") && formatted.kind === "word",
      spokenLabel,
    };
  });
});

const fullErrorMessage = computed(
  () => error.value ?? "Keystroke capture encountered an error.",
);

const conciseErrorMessage = computed(() => {
  const raw = fullErrorMessage.value;
  if (/accessibility|input monitoring|event tap/i.test(raw)) {
    return "Grant Input Monitoring in Settings, then restart.";
  }
  return raw;
});

const showSecureInputState = computed(
  () => status.value !== "error" && !paused.value && secureInputActive.value,
);

const idleMessage = computed(() => {
  if (paused.value) {
    return "Capture paused";
  }
  return status.value === "listening" ? "Type anywhere" : "Starting…";
});

const hideLabel =
  platform === "macos"
    ? "Hide HUD (reopen from menu bar)"
    : "Hide HUD (reopen from system tray)";

// Hover is unreliable in a window that isn't key, so also reveal the hide
// button whenever the window has focus.
const isFocused = ref(document.hasFocus());
const onFocus = () => (isFocused.value = true);
const onBlur = () => (isFocused.value = false);

onMounted(() => {
  window.addEventListener("focus", onFocus);
  window.addEventListener("blur", onBlur);
});

onBeforeUnmount(() => {
  window.removeEventListener("focus", onFocus);
  window.removeEventListener("blur", onBlur);
});

// Apply the leading fade mask ONLY when `.keys-row` actually overflows `.keys`.
const keysContainerRef = ref<HTMLElement | null>(null);
const isOverflowing = ref(false);

function updateOverflow(): void {
  const container = keysContainerRef.value;
  if (!container) {
    isOverflowing.value = false;
    return;
  }
  const row = container.firstElementChild as HTMLElement | null;
  if (!row) {
    isOverflowing.value = false;
    return;
  }

  const computedStyle = window.getComputedStyle(container);
  const padX =
    (Number.parseFloat(computedStyle.paddingLeft) || 0) +
    (Number.parseFloat(computedStyle.paddingRight) || 0);
  const availableWidth = container.clientWidth - padX;
  isOverflowing.value = row.scrollWidth > availableWidth + 1;
}

watch(
  keysContainerRef,
  (container, _prev, onCleanup) => {
    if (!container) {
      isOverflowing.value = false;
      return;
    }

    const row = container.firstElementChild as HTMLElement | null;
    const observer = new ResizeObserver(() => {
      updateOverflow();
    });
    observer.observe(container);
    if (row) {
      observer.observe(row);
    }
    updateOverflow();

    onCleanup(() => {
      observer.disconnect();
    });
  },
  { flush: "post" },
);

watch([keycaps, hudSize, effectiveClickThrough], () => updateOverflow(), {
  flush: "post",
});

/** The whole HUD is a drag handle, except interactive buttons or when locked. */
function startDrag(event: PointerEvent): void {
  if (
    effectiveClickThrough.value ||
    event.button !== 0 ||
    (event.target as Element | null)?.closest("button, [role='button']")
  ) {
    return;
  }

  try {
    getCurrentWindow()
      .startDragging()
      .catch((cause) => {
        console.error("Could not start dragging the window:", cause);
      });
  } catch {
    // Ignore outside Tauri runtime.
  }
}

function hide(): void {
  settingsCommands.updateSettings({ windowVisible: false }).catch((cause) => {
    console.error("Could not hide the window:", cause);
  });
}

async function onRetry(): Promise<void> {
  if (retrying.value) {
    return;
  }
  retrying.value = true;
  try {
    await retry();
  } finally {
    retrying.value = false;
  }
}

function onOpenSettings(): void {
  settingsCommands.openSettingsWindow("general").catch((cause) => {
    console.error("Could not open settings window:", cause);
  });
}

/**
 * Takes a leaving keycap out of the flow where it currently sits, so it can
 * fade out in place while the remaining keycaps glide over.
 */
function pinLeavingKeycap(el: Element): void {
  const keycap = el as HTMLElement;
  keycap.style.left = `${keycap.offsetLeft}px`;
  keycap.style.top = `${keycap.offsetTop}px`;
  keycap.style.width = `${keycap.offsetWidth}px`;
  keycap.style.position = "absolute";
}
</script>

<template>
  <main
    class="hud"
    :class="{
      'hud--focused': isFocused,
      'hud--error': status === 'error',
      'hud--click-through': effectiveClickThrough,
    }"
    :data-hud-size="hudSize"
    :style="{ opacity: hudOpacity }"
    @pointerdown="startDrag"
  >
    <div v-if="!effectiveClickThrough" class="hide-slot">
      <button
        class="hide"
        type="button"
        :aria-label="hideLabel"
        :title="hideLabel"
        @pointerdown.stop
        @click="hide"
      >
        <span class="hide-pill" aria-hidden="true">
          <svg viewBox="0 0 10 10">
            <path d="M2.5 2.5l5 5M7.5 2.5l-5 5" />
          </svg>
        </span>
      </button>
    </div>

    <div
      v-if="status === 'error'"
      class="error-state"
      role="alert"
      :title="fullErrorMessage"
    >
      <div class="error-layout">
        <div class="error-main">
          <span class="error-icon" aria-hidden="true">!</span>
          <span class="error-text">{{ conciseErrorMessage }}</span>
        </div>
        <div class="error-actions">
          <button
            type="button"
            class="hud-btn hud-btn--primary"
            :disabled="retrying"
            @pointerdown.stop
            @click="onRetry"
          >
            {{ retrying ? "…" : "Retry" }}
          </button>
          <button
            type="button"
            class="hud-btn"
            @pointerdown.stop
            @click="onOpenSettings"
          >
            Settings
          </button>
        </div>
      </div>
    </div>

    <template v-else>
      <section
        v-if="!showSecureInputState"
        ref="keysContainerRef"
        class="keys"
        :class="{ 'keys--overflowing': isOverflowing }"
        aria-live="polite"
        aria-label="Recent keys"
      >
        <TransitionGroup
          tag="div"
          class="keys-row"
          name="keycap"
          @before-leave="pinLeavingKeycap"
        >
          <kbd
            v-for="cap in keycaps"
            :key="cap.id"
            class="keycap"
            :class="[
              `keycap--${cap.kind}`,
              `keycap--${cap.category}`,
              {
                'keycap--chord': cap.isChord,
                'keycap--latest': cap.age === 0,
                'keycap--wide': cap.wide,
              },
            ]"
            :style="{ '--age': cap.age }"
            :title="cap.spokenLabel"
          >
            <span
              v-if="cap.isChord"
              class="keycap-chord"
              aria-hidden="true"
            >
              <template
                v-for="(mod, mIdx) in cap.chordModifiers"
                :key="`${cap.id}-m-${mIdx}`"
              >
                <span class="chord-mod">{{ mod.label }}</span>
                <span v-if="cap.chordSeparator" class="chord-sep">{{
                  cap.chordSeparator
                }}</span>
              </template>
              <span class="chord-main">{{ cap.label }}</span>
            </span>
            <span
              v-else
              class="keycap-text"
              :aria-hidden="cap.label !== cap.spokenLabel ? 'true' : undefined"
              >{{ cap.label }}</span
            >
            <span
              v-if="cap.count > 1"
              :key="cap.pulse"
              class="keycap-badge"
              aria-hidden="true"
              >×{{ cap.count }}</span
            >
            <span
              v-if="cap.isChord || cap.label !== cap.spokenLabel"
              class="visually-hidden"
              >{{ cap.spokenLabel }}</span
            >
          </kbd>
        </TransitionGroup>
      </section>

      <Transition name="fade">
        <div
          v-if="showSecureInputState"
          class="message message--secure"
          role="status"
          aria-live="polite"
        >
          <span class="secure-pill">
            <svg viewBox="0 0 14 14" fill="none" aria-hidden="true">
              <rect
                x="2.5"
                y="6.2"
                width="9"
                height="6.3"
                rx="1.6"
                stroke="currentColor"
                stroke-width="1.35"
              />
              <path
                d="M4.5 6.2V4.5a2.5 2.5 0 0 1 5 0v1.7"
                stroke="currentColor"
                stroke-width="1.35"
                stroke-linecap="round"
              />
            </svg>
            <span>Paused — Secure Input</span>
          </span>
        </div>
        <p v-else-if="keycaps.length === 0" class="message">
          {{ idleMessage }}
        </p>
      </Transition>
    </template>
  </main>
</template>

<style scoped>
.hud {
  /* Exact HUD size metrics matching `hud_dimensions()` in `src-tauri/src/windows.rs`.
     Default = medium: keycap 48, gap 8, padX 14, hideSlot 36, height 76. */
  --hud-keycap: 48px;
  --hud-gap: 8px;
  --hud-pad-x: 14px;
  --hud-hide-slot: 36px;
  --hud-height: 76px;
  --keycap-symbol-size: 20px;
  --keycap-word-size: 13px;
  --keycap-pad-x: 12px;
  --keycap-max-width: 128px;
  --keycap-chord-max-width: 210px;
  --keycap-wide-min: 82px;
  --badge-height: 18px;
  --badge-font-size: 10.5px;
  --ease-out: cubic-bezier(0.23, 1, 0.32, 1);

  position: relative;
  display: flex;
  align-items: center;
  width: 100%;
  height: 100%;
  min-height: var(--hud-height);
  padding-inline: var(--hud-pad-x);
  border-radius: var(--st-hud-radius, 25px);
  font-family: var(--st-font-family);
  overflow: hidden;
  transition:
    background-color 180ms ease,
    box-shadow 180ms ease,
    opacity 150ms ease;
}

.hud[data-hud-size="compact"] {
  --hud-keycap: 40px;
  --hud-gap: 6px;
  --hud-pad-x: 12px;
  --hud-hide-slot: 32px;
  --hud-height: 64px;
  --keycap-symbol-size: 17px;
  --keycap-word-size: 11px;
  --keycap-pad-x: 9px;
  --keycap-max-width: 104px;
  --keycap-chord-max-width: 172px;
  --keycap-wide-min: 68px;
  --badge-height: 16px;
  --badge-font-size: 10px;
}

.hud[data-hud-size="medium"] {
  --hud-keycap: 48px;
  --hud-gap: 8px;
  --hud-pad-x: 14px;
  --hud-hide-slot: 36px;
  --hud-height: 76px;
  --keycap-symbol-size: 20px;
  --keycap-word-size: 13px;
  --keycap-pad-x: 12px;
  --keycap-max-width: 128px;
  --keycap-chord-max-width: 210px;
  --keycap-wide-min: 82px;
  --badge-height: 18px;
  --badge-font-size: 10.5px;
}

.hud[data-hud-size="large"] {
  --hud-keycap: 58px;
  --hud-gap: 10px;
  --hud-pad-x: 16px;
  --hud-hide-slot: 40px;
  --hud-height: 92px;
  --keycap-symbol-size: 24px;
  --keycap-word-size: 15px;
  --keycap-pad-x: 14px;
  --keycap-max-width: 152px;
  --keycap-chord-max-width: 248px;
  --keycap-wide-min: 98px;
  --badge-height: 20px;
  --badge-font-size: 11.5px;
}

.hud--click-through {
  pointer-events: none;
}

/* ── Surface modes ────────────────────────────────────────────────────── */

/* Translucent & solid themes paint their themed surface on EVERY platform.
   Keep shadows strictly inset: `.hud` fills 100% of the frameless window
   viewport, so an outer `box-shadow` paints into the transparent corner
   triangles and clips sharply against the rectangular window bounds (and on
   macOS causes WindowServer to treat the full rectangle as shadow-casting). */
:root[data-hud-surface="translucent"] .hud,
:root[data-hud-surface="solid"] .hud {
  background: var(--st-hud-bg);
  box-shadow:
    inset 0 0 0 1px var(--st-hud-border),
    inset 0 1px 0 var(--st-hud-highlight);
}

/* macOS native Liquid Glass stays transparent so the system material shines. */
:root[data-platform="macos"][data-hud-surface="native-glass"] .hud {
  background: transparent;
  box-shadow: none;
}

/* Windows/Linux fallback when a native-glass theme is active. */
:root:not([data-platform="macos"])[data-hud-surface="native-glass"] .hud {
  background: var(--st-hud-bg-fallback);
  box-shadow:
    inset 0 0 0 1px var(--st-hud-border),
    inset 0 1px 0 var(--st-hud-highlight);
}

/* ── Hide slot & accessible button ────────────────────────────────────── */

.hide-slot {
  display: grid;
  flex: none;
  place-items: center;
  width: var(--hud-hide-slot);
  height: 100%;
  margin-left: calc(var(--hud-pad-x) * -0.25);
  margin-right: calc(var(--hud-pad-x) * 0.25);
}

.hide {
  display: grid;
  place-items: center;
  width: 24px;
  height: 24px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: var(--st-hud-control-fg);
  cursor: pointer;
  opacity: 0;
  transition: opacity 150ms ease;
}

.hide-pill {
  display: grid;
  place-items: center;
  width: 18px;
  height: 18px;
  border-radius: 50%;
  background: var(--st-hud-control-bg);
  box-shadow: inset 0 0 0 0.5px var(--st-hud-control-border);
  transition:
    transform 120ms var(--ease-out),
    background-color 140ms ease,
    color 140ms ease;
}

.hide svg {
  width: 9px;
  height: 9px;
  fill: none;
  stroke: currentColor;
  stroke-linecap: round;
  stroke-width: 1.6;
}

.hud:hover .hide,
.hud--focused .hide,
.hud--error .hide,
.hide:focus-visible {
  opacity: 1;
}

.hide:hover .hide-pill {
  background: var(--st-key-bg);
  color: var(--st-key-fg);
}

.hide:active .hide-pill {
  transform: scale(0.92);
}

.hide:focus-visible {
  outline: 2px solid var(--st-ui-focus-ring);
  outline-offset: 1px;
}

/* ── Keys lane & overflow fade ────────────────────────────────────────── */

.keys {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: flex-end;
  flex: 1;
  min-width: 0;
  height: 100%;
  /* Subtle bleed allows repeat pills and latest-key glow to render unclipped
     while preserving exact content width for overflow detection. */
  padding-inline: 4px 6px;
  margin-inline: -4px -6px;
  overflow: hidden;
}

.keys--overflowing {
  -webkit-mask-image: linear-gradient(to right, transparent, #000 24px);
  mask-image: linear-gradient(to right, transparent, #000 24px);
}

.keys-row {
  display: flex;
  align-items: center;
  flex: none;
  gap: var(--hud-gap);
  /* Centered while the keys fit; pinned to the newest key once they overflow. */
  margin-inline: auto;
}

/* ── Semantic keycaps ─────────────────────────────────────────────────── */

.keycap {
  --cap-border: var(--st-key-border);
  --cap-highlight: var(--st-key-highlight);
  --cap-shadow: var(--st-key-shadow);

  position: relative;
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  min-width: var(--hud-keycap);
  max-width: var(--keycap-max-width);
  height: var(--hud-keycap);
  padding-inline: var(--keycap-pad-x);
  border-radius: var(--st-key-radius, 11px);
  background: var(--st-key-bg);
  box-shadow:
    inset 0 0 0 0.5px var(--cap-border),
    inset 0 0.5px 0 var(--cap-highlight),
    var(--cap-shadow);
  color: var(--st-key-fg);
  font-family: var(--st-font-family);
  font-size: var(--keycap-symbol-size);
  font-weight: var(--st-key-weight, 500);
  line-height: 1;
  /* Floor prevents older keycaps from vanishing when keyCount >= 7. */
  opacity: max(
    var(--st-hud-age-min-opacity, 0.36),
    calc(1 - var(--age) * var(--st-hud-age-fade-step, 0.11))
  );
  transition:
    opacity 200ms var(--ease-out),
    box-shadow 180ms ease;
}

.keycap--modifier {
  --cap-border: var(--st-key-mod-border);
  --cap-highlight: var(--st-key-mod-highlight);
  --cap-shadow: var(--st-key-mod-shadow);
  background: var(--st-key-mod-bg);
  color: var(--st-key-mod-fg);
}

.keycap--action,
.keycap--function {
  --cap-border: var(--st-key-act-border);
  --cap-highlight: var(--st-key-act-highlight);
  --cap-shadow: var(--st-key-act-shadow);
  background: var(--st-key-act-bg);
  color: var(--st-key-act-fg);
}

.keycap--function {
  font-variant-numeric: tabular-nums;
}

.keycap--chord {
  --cap-border: var(--st-key-mod-border);
  --cap-highlight: var(--st-key-mod-highlight);
  max-width: var(--keycap-chord-max-width);
  background: color-mix(in srgb, var(--st-key-mod-bg) 52%, var(--st-key-bg));
  color: var(--st-key-fg);
}

.keycap--latest {
  box-shadow:
    inset 0 0 0 1px var(--st-key-latest-border),
    inset 0 0.5px 0 var(--cap-highlight),
    var(--cap-shadow),
    var(--st-key-latest-glow);
}

.keycap--word {
  font-size: var(--keycap-word-size);
  letter-spacing: var(--st-key-word-spacing, 0.01em);
}

.keycap--wide {
  min-width: var(--keycap-wide-min);
}

.keycap-text {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.keycap-chord {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  overflow: hidden;
  white-space: nowrap;
}

.chord-mod {
  color: var(--st-key-mod-fg);
}

.chord-sep {
  opacity: 0.52;
  font-size: 0.82em;
}

.chord-main {
  color: var(--st-key-fg);
}

/* ── Repeat count pill (×N) ───────────────────────────────────────────── */

.keycap-badge {
  position: absolute;
  top: -5px;
  right: -5px;
  z-index: 1;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: var(--badge-height);
  height: var(--badge-height);
  padding-inline: 4px;
  border-radius: 999px;
  background: var(--st-key-badge-bg);
  color: var(--st-key-badge-fg);
  box-shadow:
    0 0 0 1px var(--st-key-badge-border),
    0 1px 3px rgba(0, 0, 0, 0.28);
  font-size: var(--badge-font-size);
  font-weight: 700;
  font-variant-numeric: tabular-nums;
  line-height: 1;
  letter-spacing: -0.01em;
  pointer-events: none;
  animation: badge-pulse 170ms var(--ease-out);
}

@keyframes badge-pulse {
  from {
    transform: scale(1.18);
  }
  to {
    transform: scale(1);
  }
}

/* ── Keycap transitions ───────────────────────────────────────────────── */

.keycap-move {
  transition: transform 240ms var(--ease-out);
}

.keycap-enter-active {
  transition:
    transform 220ms var(--ease-out),
    opacity 180ms var(--ease-out);
}

.keycap-leave-active {
  transition:
    transform 160ms var(--ease-out),
    opacity 150ms var(--ease-out);
}

/* Keys arrive at the trailing edge and leave from the leading edge. */
.keycap.keycap-enter-from {
  opacity: 0;
  transform: translateY(5px) scale(0.9);
}

.keycap.keycap-leave-to {
  opacity: 0;
  transform: translateX(-6px) scale(0.9);
}

/* ── Idle & Secure Input messages ─────────────────────────────────────── */

.message {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  margin: 0;
  padding-inline: calc(var(--hud-pad-x) + var(--hud-hide-slot));
  color: var(--st-hud-message-fg);
  font-size: 13px;
  font-weight: 500;
  pointer-events: none;
}

.hud--click-through .message {
  padding-inline: var(--hud-pad-x);
}

.secure-pill {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 5px 11px;
  border-radius: 999px;
  background: var(--st-hud-control-bg);
  box-shadow: inset 0 0 0 1px var(--st-hud-control-border);
  color: var(--st-key-fg);
  font-size: 12px;
  font-weight: 600;
  letter-spacing: -0.01em;
}

.secure-pill svg {
  width: 13px;
  height: 13px;
  flex: none;
  color: var(--st-key-mod-fg);
}

.fade-enter-active,
.fade-leave-active {
  transition: opacity 180ms ease;
}

.fade-enter-from,
.fade-leave-to {
  opacity: 0;
}

/* ── Interactive error state ──────────────────────────────────────────── */

.error-state {
  container-type: inline-size;
  flex: 1;
  min-width: 0;
}

.error-layout {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.error-main {
  display: flex;
  flex: 1;
  align-items: center;
  gap: 8px;
  min-width: 0;
}

.error-icon {
  display: grid;
  flex: none;
  place-items: center;
  width: 20px;
  height: 20px;
  border-radius: 50%;
  background: var(--st-hud-danger-bg);
  color: var(--st-hud-danger-fg);
  font-size: 12px;
  font-weight: 700;
  line-height: 1;
}

.error-text {
  display: -webkit-box;
  flex: 1;
  min-width: 0;
  overflow: hidden;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  line-clamp: 2;
  color: var(--st-key-fg);
  font-size: 11.5px;
  font-weight: 500;
  line-height: 1.25;
}

.error-actions {
  display: flex;
  flex: none;
  align-items: center;
  gap: 5px;
  pointer-events: auto;
}

@container (max-width: 225px) {
  .error-layout {
    flex-direction: column;
    align-items: stretch;
    justify-content: center;
    gap: 5px;
  }

  .error-main {
    gap: 6px;
  }

  .error-icon {
    width: 16px;
    height: 16px;
    font-size: 10px;
  }

  .error-text {
    -webkit-line-clamp: 1;
    line-clamp: 1;
    font-size: 11px;
  }

  .hud-btn {
    height: 21px;
    padding-inline: 7px;
    font-size: 10.5px;
  }
}

.hud-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  height: 24px;
  padding-inline: 8px;
  border: 1px solid var(--st-hud-control-border);
  border-radius: 7px;
  background: var(--st-hud-control-bg);
  color: var(--st-hud-control-fg);
  font-size: 11px;
  font-weight: 600;
  line-height: 1;
  white-space: nowrap;
  cursor: pointer;
  pointer-events: auto;
  transition:
    transform 120ms var(--ease-out),
    background-color 140ms ease,
    color 140ms ease,
    border-color 140ms ease;
}

.hud-btn:hover:not(:disabled) {
  background: var(--st-key-bg);
  color: var(--st-key-fg);
  border-color: var(--st-key-border);
}

.hud-btn:active:not(:disabled) {
  transform: scale(0.96);
}

.hud-btn:disabled {
  opacity: 0.55;
  cursor: default;
}

.hud-btn:focus-visible {
  outline: 2px solid var(--st-ui-focus-ring);
  outline-offset: 1px;
}

.hud-btn--primary {
  background: var(--st-key-badge-bg);
  color: var(--st-key-badge-fg);
  border-color: transparent;
}

.hud-btn--primary:hover:not(:disabled) {
  background: var(--st-key-badge-bg);
  color: var(--st-key-badge-fg);
  border-color: var(--st-key-latest-border);
  filter: brightness(1.06);
}

/* ── Accessibility ────────────────────────────────────────────────────── */

.visually-hidden {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip-path: inset(50%);
  white-space: nowrap;
}

@media (prefers-reduced-motion: reduce) {
  .hud,
  .keycap,
  .keycap-move,
  .keycap-enter-active,
  .keycap-leave-active,
  .fade-enter-active,
  .fade-leave-active,
  .hide,
  .hide-pill,
  .hud-btn {
    transition: none;
  }

  .keycap-badge {
    animation: none;
  }

  .keycap.keycap-enter-from,
  .keycap.keycap-leave-to,
  .hide:active .hide-pill,
  .hud-btn:active:not(:disabled) {
    transform: none;
  }
}

@media (prefers-contrast: more) {
  .keycap {
    box-shadow: inset 0 0 0 1px var(--st-key-fg);
  }

  .hud-btn {
    border-color: var(--st-key-fg);
  }
}
</style>
