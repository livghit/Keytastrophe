<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useKeystrokeStream } from "./composables/useKeystrokeStream";
import {
  DEFAULT_KEY_COUNT,
  settingsCommands,
  useSettings,
} from "./composables/useSettings";
import { toKeycap } from "./keycaps";

const settings = useSettings();
const paused = computed(() => settings.value?.paused ?? false);
const { keys, status, error, clear } = useKeystrokeStream(
  () => settings.value?.keyCount ?? DEFAULT_KEY_COUNT,
);
const appWindow = getCurrentWindow();

// Pausing wipes what's on screen, so nothing typed before stays visible.
watch(paused, (isPaused) => {
  if (isPaused) {
    clear();
  }
});

const keycaps = computed(() =>
  keys.value.map((key, index) => ({
    id: key.id,
    // 0 for the newest key; older keys fade back.
    age: keys.value.length - 1 - index,
    ...toKeycap(key.label),
  })),
);

const message = computed(() => {
  if (status.value === "error") {
    return error.value ?? "Something went wrong.";
  }

  if (paused.value) {
    return "Capture paused";
  }

  return status.value === "listening" ? "Type anywhere" : "Starting…";
});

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

/** The whole window is a drag handle, except its buttons. */
function startDrag(event: PointerEvent) {
  if (event.button !== 0 || (event.target as Element).closest("button")) {
    return;
  }

  appWindow.startDragging().catch((cause) => {
    console.error("Could not start dragging the window:", cause);
  });
}

/** The app keeps running in the menu bar, where the window can be shown again. */
function hide() {
  settingsCommands.setWindowVisible(false).catch((cause) => {
    console.error("Could not hide the window:", cause);
  });
}

/**
 * Takes a leaving keycap out of the flow where it currently sits, so it can
 * fade out in place while the remaining keycaps slide over.
 */
function pinLeavingKeycap(el: Element) {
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
    :class="{ 'hud--focused': isFocused }"
    @pointerdown="startDrag"
  >
    <button
      class="hide"
      type="button"
      aria-label="Hide window"
      title="Hide (show it again from the menu bar)"
      @click="hide"
    >
      <svg viewBox="0 0 10 10" aria-hidden="true">
        <path d="M2.5 2.5l5 5M7.5 2.5l-5 5" />
      </svg>
    </button>

    <p
      v-if="status === 'error'"
      class="message message--error"
      role="alert"
      :title="message"
    >
      <span class="message-icon" aria-hidden="true">!</span>
      <span class="message-text">{{ message }}</span>
    </p>

    <template v-else>
      <section class="keys" aria-live="polite" aria-label="Recent keys">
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
            :class="[`keycap--${cap.kind}`, { 'keycap--wide': cap.wide }]"
            :style="{ '--age': cap.age }"
            :title="cap.name"
          >
            <span
              class="keycap-text"
              :aria-hidden="cap.text !== cap.name ? 'true' : undefined"
              >{{ cap.text }}</span
            >
            <span v-if="cap.text !== cap.name" class="visually-hidden">{{
              cap.name
            }}</span>
          </kbd>
        </TransitionGroup>
      </section>

      <Transition name="fade">
        <p v-if="keycaps.length === 0" class="message">{{ message }}</p>
      </Transition>
    </template>
  </main>
</template>

<style scoped>
.hud {
  /* Inner radii stay concentric with the window's corner radius (25px).
     Keycap metrics must match hud_width() in src-tauri/src/windows.rs. */
  --hud-radius: 25px;
  --hud-inset: 14px;
  --keycap-size: 48px;
  --keycap-radius: calc(var(--hud-radius) - var(--hud-inset));
  --ease-out: cubic-bezier(0.22, 1, 0.36, 1);

  position: relative;
  display: flex;
  align-items: center;
  height: 100%;
  padding-inline: var(--hud-inset);
  border-radius: var(--hud-radius);
  overflow: hidden;
}

/* macOS draws Liquid Glass behind the page; elsewhere, paint a surface. */
:root:not([data-platform="macos"]) .hud {
  background: var(--hud-fallback);
  box-shadow: inset 0 0 0 1px var(--hud-stroke);
}

/* ── Keys ─────────────────────────────────────────────────────────────── */

.keys {
  position: relative;
  display: flex;
  justify-content: flex-end;
  flex: 1;
  min-width: 0;
  padding-block: 4px;
  overflow: hidden;
  /* If wide keys overflow, the oldest fade out past the leading edge. */
  mask-image: linear-gradient(to right, transparent, #000 24px);
}

.keys-row {
  display: flex;
  flex: none;
  gap: 8px;
  /* Centered while the keys fit; pinned to the newest key once they don't. */
  margin-inline: auto;
}

.keycap {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  min-width: var(--keycap-size);
  max-width: 128px;
  height: var(--keycap-size);
  padding-inline: 12px;
  border-radius: var(--keycap-radius);
  background: var(--keycap-fill);
  box-shadow:
    inset 0 0 0 0.5px var(--keycap-edge),
    inset 0 0.5px 0 var(--keycap-highlight),
    var(--keycap-shadow);
  color: var(--label);
  font-family: inherit;
  font-size: 20px;
  font-weight: 500;
  line-height: 1;
  opacity: calc(1 - var(--age) * 0.16);
  transition: opacity 240ms var(--ease-out);
}

.keycap--word {
  font-size: 13px;
  letter-spacing: 0.01em;
}

.keycap--wide {
  min-width: 84px;
}

.keycap-text {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.keycap-move,
.keycap-enter-active,
.keycap-leave-active {
  transition:
    transform 320ms var(--ease-out),
    opacity 240ms var(--ease-out);
}

/* Keys arrive at the trailing edge and leave from the leading edge. */
.keycap-enter-from {
  opacity: 0;
  transform: translateY(6px) scale(0.8);
}

.keycap-leave-to {
  opacity: 0;
  transform: translateX(-8px) scale(0.8);
}

/* ── Messages ─────────────────────────────────────────────────────────── */

.message {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 10px;
  margin: 0;
  padding-inline: 28px;
  color: var(--label-secondary);
  font-size: 13px;
  font-weight: 500;
  pointer-events: none;
}

.message--error {
  justify-content: flex-start;
  color: var(--label);
  font-size: 12px;
  font-weight: 400;
  line-height: 1.25;
}

.message-icon {
  display: grid;
  flex: none;
  place-items: center;
  width: 20px;
  height: 20px;
  border-radius: 50%;
  background: var(--danger);
  color: #fff;
  font-size: 13px;
  font-weight: 700;
}

.message-text {
  display: -webkit-box;
  overflow: hidden;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 4;
  line-clamp: 4;
}

.fade-enter-active,
.fade-leave-active {
  transition: opacity 200ms ease;
}

.fade-enter-from,
.fade-leave-to {
  opacity: 0;
}

/* ── Hide button ──────────────────────────────────────────────────────── */

.hide {
  position: absolute;
  top: 7px;
  left: 7px;
  z-index: 1;
  display: grid;
  place-items: center;
  width: 16px;
  height: 16px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: var(--keycap-fill);
  box-shadow: inset 0 0 0 0.5px var(--keycap-edge);
  color: var(--label-secondary);
  opacity: 0;
  transition:
    opacity 150ms ease,
    transform 100ms ease-out;
}

.hide svg {
  width: 8px;
  height: 8px;
  fill: none;
  stroke: currentColor;
  stroke-linecap: round;
  stroke-width: 1.5;
}

.hud:hover .hide,
.hud--focused .hide,
.hide:focus-visible {
  opacity: 1;
}

.hide:hover {
  color: var(--label);
}

.hide:active {
  transform: scale(0.9);
}

.hide:focus-visible {
  outline: 2px solid var(--focus-ring);
  outline-offset: 1px;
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
  .keycap-move {
    transition: none;
  }

  .keycap-enter-from,
  .keycap-leave-to {
    transform: none;
  }
}

@media (prefers-contrast: more) {
  .keycap {
    box-shadow: inset 0 0 0 1px var(--label-secondary);
  }
}
</style>
