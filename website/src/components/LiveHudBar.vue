<script setup lang="ts">
import { computed } from "vue";
import type { HudSize } from "../../../src/composables/useSettings";
import type { DisplayKeycap } from "../keyMap";
import { themeToCssVars, type ResolvedTheme } from "../themes";

interface Props {
  theme: ResolvedTheme;
  keycaps: readonly DisplayKeycap[];
  hudSize?: HudSize;
  idleMessage?: string;
  showClearControl?: boolean;
  staticRender?: boolean;
}

const props = withDefaults(defineProps<Props>(), {
  hudSize: "medium",
  idleMessage: "Type anywhere on your keyboard",
  showClearControl: true,
  staticRender: false,
});

const emit = defineEmits<{
  clear: [];
}>();

const cssVars = computed(() => themeToCssVars(props.theme));

function pinLeavingKeycap(el: Element): void {
  const keycap = el as HTMLElement;
  keycap.style.left = `${keycap.offsetLeft}px`;
  keycap.style.top = `${keycap.offsetTop}px`;
  keycap.style.width = `${keycap.offsetWidth}px`;
  keycap.style.position = "absolute";
}
</script>

<template>
  <div
    class="live-hud"
    :class="{ 'live-hud--static': staticRender }"
    :data-surface="theme.hud.surfaceMode"
    :data-appearance="theme.appearance"
    :data-hud-size="hudSize"
    :style="cssVars"
    role="region"
    aria-label="Keytastrophe floating HUD"
  >
    <div class="hud-hide-slot">
      <button
        v-if="showClearControl"
        type="button"
        class="hud-hide-btn"
        aria-label="Clear displayed keystrokes"
        title="Clear HUD"
        @click="emit('clear')"
      >
        <span class="hud-hide-pill" aria-hidden="true">
          <svg viewBox="0 0 10 10" fill="none">
            <path
              d="M2.6 2.6l4.8 4.8M7.4 2.6l-4.8 4.8"
              stroke="currentColor"
              stroke-width="1.5"
              stroke-linecap="round"
            />
          </svg>
        </span>
      </button>
      <span v-else class="hud-hide-pill hud-hide-pill--decorative" aria-hidden="true">
        <svg viewBox="0 0 10 10" fill="none">
          <path
            d="M2.6 2.6l4.8 4.8M7.4 2.6l-4.8 4.8"
            stroke="currentColor"
            stroke-width="1.5"
            stroke-linecap="round"
          />
        </svg>
      </span>
    </div>

    <div class="hud-keys" aria-live="polite">
      <TransitionGroup
        v-if="!staticRender"
        tag="div"
        name="hud-cap"
        class="hud-keys-row"
        @before-leave="pinLeavingKeycap"
      >
        <kbd
          v-for="cap in keycaps"
          :key="cap.id"
          class="hud-keycap"
          :class="[
            `hud-keycap--${cap.kind}`,
            `hud-keycap--${cap.category}`,
            {
              'hud-keycap--latest': cap.age === 0,
              'hud-keycap--wide': cap.wide,
              'hud-keycap--chord-start': cap.chordStart,
            },
          ]"
          :style="{ '--age': cap.age }"
          :title="cap.spokenLabel"
        >
          <span
            class="hud-keycap-text"
            :aria-hidden="cap.label !== cap.spokenLabel ? 'true' : undefined"
            >{{ cap.label }}</span
          >
          <span
            v-if="cap.count > 1"
            :key="cap.pulse"
            class="hud-keycap-badge"
            aria-hidden="true"
            >×{{ cap.count }}</span
          >
          <span v-if="cap.label !== cap.spokenLabel" class="visually-hidden">
            {{ cap.spokenLabel }}
          </span>
        </kbd>
      </TransitionGroup>

      <div v-else class="hud-keys-row">
        <kbd
          v-for="cap in keycaps"
          :key="cap.id"
          class="hud-keycap"
          :class="[
            `hud-keycap--${cap.kind}`,
            `hud-keycap--${cap.category}`,
            {
              'hud-keycap--latest': cap.age === 0,
              'hud-keycap--wide': cap.wide,
              'hud-keycap--chord-start': cap.chordStart,
            },
          ]"
          :style="{ '--age': cap.age }"
        >
          <span class="hud-keycap-text">{{ cap.label }}</span>
          <span v-if="cap.count > 1" class="hud-keycap-badge" aria-hidden="true">
            ×{{ cap.count }}
          </span>
        </kbd>
      </div>
    </div>

    <Transition name="hud-idle">
      <p v-if="keycaps.length === 0" class="hud-idle-message">
        {{ idleMessage }}
      </p>
    </Transition>
  </div>
</template>

<style scoped>
.live-hud {
  /* Exact HUD metrics matching `src/HudWindow.vue` and `src-tauri/src/windows.rs` */
  --hud-keycap: 48px;
  --hud-gap: 8px;
  --hud-pad-x: 14px;
  --hud-hide-slot: 30px;
  --hud-height: 76px;
  --keycap-symbol-size: 20px;
  --keycap-word-size: 13px;
  --keycap-pad-x: 12px;
  --keycap-max-width: 128px;
  --keycap-wide-min: 84px;
  --badge-height: 18px;
  --badge-font-size: 10.5px;

  position: relative;
  display: inline-flex;
  align-items: center;
  min-width: 320px;
  max-width: 100%;
  min-height: var(--hud-height);
  padding: 10px calc(var(--hud-pad-x) + 4px) 10px var(--hud-pad-x);
  border-radius: var(--st-hud-radius, 25px);
  font-family: var(--st-font-family);
  box-shadow:
    inset 0 0 0 1px var(--st-hud-border),
    inset 0 1px 0 var(--st-hud-highlight),
    var(--st-hud-shadow);
  transition:
    background-color 180ms ease,
    border-radius 180ms ease,
    box-shadow 180ms ease,
    min-height 200ms var(--ease-out);
  user-select: none;
}

.live-hud[data-hud-size="compact"] {
  --hud-keycap: 40px;
  --hud-gap: 6px;
  --hud-pad-x: 12px;
  --hud-hide-slot: 26px;
  --hud-height: 64px;
  --keycap-symbol-size: 17px;
  --keycap-word-size: 11px;
  --keycap-pad-x: 9px;
  --keycap-max-width: 104px;
  --keycap-wide-min: 68px;
  --badge-height: 16px;
  --badge-font-size: 10px;
  min-width: 280px;
}

.live-hud[data-hud-size="medium"] {
  --hud-keycap: 48px;
  --hud-gap: 8px;
  --hud-pad-x: 14px;
  --hud-hide-slot: 30px;
  --hud-height: 76px;
  --keycap-symbol-size: 20px;
  --keycap-word-size: 13px;
  --keycap-pad-x: 12px;
  --keycap-max-width: 128px;
  --keycap-wide-min: 84px;
  --badge-height: 18px;
  --badge-font-size: 10.5px;
}

.live-hud[data-hud-size="large"] {
  --hud-keycap: 58px;
  --hud-gap: 10px;
  --hud-pad-x: 16px;
  --hud-hide-slot: 34px;
  --hud-height: 92px;
  --keycap-symbol-size: 24px;
  --keycap-word-size: 15px;
  --keycap-pad-x: 14px;
  --keycap-max-width: 152px;
  --keycap-wide-min: 98px;
  --badge-height: 20px;
  --badge-font-size: 11.5px;
  min-width: 360px;
}

/* Surface modes matching Keytastrophe desktop rendering */
.live-hud[data-surface="native-glass"][data-appearance="dark"] {
  background: linear-gradient(
    180deg,
    rgba(38, 41, 52, 0.56) 0%,
    rgba(22, 24, 30, 0.48) 100%
  );
  backdrop-filter: blur(var(--st-hud-blur, 20px)) saturate(190%);
  -webkit-backdrop-filter: blur(var(--st-hud-blur, 20px)) saturate(190%);
}

.live-hud[data-surface="native-glass"][data-appearance="light"] {
  background: linear-gradient(
    180deg,
    rgba(255, 255, 255, 0.68) 0%,
    rgba(244, 246, 252, 0.58) 100%
  );
  backdrop-filter: blur(var(--st-hud-blur, 20px)) saturate(190%);
  -webkit-backdrop-filter: blur(var(--st-hud-blur, 20px)) saturate(190%);
}

.live-hud[data-surface="translucent"] {
  background: var(--st-hud-bg);
  backdrop-filter: blur(var(--st-hud-blur, 18px));
  -webkit-backdrop-filter: blur(var(--st-hud-blur, 18px));
}

.live-hud[data-surface="solid"] {
  background: var(--st-hud-bg);
}

/* Hide / clear button slot */
.hud-hide-slot {
  display: grid;
  flex: none;
  place-items: center;
  width: var(--hud-hide-slot);
  margin-right: 6px;
}

.hud-hide-btn {
  display: grid;
  place-items: center;
  width: 24px;
  height: 24px;
  padding: 0;
  border: 0;
  border-radius: 50%;
  background: transparent;
  color: var(--st-hud-control-fg);
  opacity: 0.58;
  transition:
    opacity 150ms ease,
    transform 120ms var(--ease-out);
}

.hud-hide-btn:focus-visible {
  opacity: 1;
}

@media (hover: hover) and (pointer: fine) {
  .live-hud:hover .hud-hide-btn {
    opacity: 0.95;
  }

  .hud-hide-btn:hover .hud-hide-pill {
    background: var(--st-key-bg);
    color: var(--st-key-fg);
  }
}

.hud-hide-btn:active .hud-hide-pill {
  transform: scale(0.92);
}

.hud-hide-pill {
  display: grid;
  place-items: center;
  width: 18px;
  height: 18px;
  border-radius: 50%;
  background: var(--st-hud-control-bg);
  color: var(--st-hud-control-fg);
  box-shadow: inset 0 0 0 0.5px var(--st-hud-control-border);
  transition:
    transform 120ms var(--ease-out),
    background-color 140ms ease,
    color 140ms ease;
}

.hud-hide-pill--decorative {
  opacity: 0.62;
}

.hud-hide-pill svg {
  width: 9px;
  height: 9px;
}

/* Keys lane */
.hud-keys {
  position: relative;
  display: flex;
  flex: 1;
  align-items: center;
  justify-content: center;
  min-width: 0;
  padding: 4px 6px 4px 2px;
}

.hud-keys-row {
  position: relative;
  display: inline-flex;
  align-items: center;
  gap: var(--hud-gap);
}

/* Semantic keycaps */
.hud-keycap {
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
    inset 0 0 0 0.75px var(--cap-border),
    inset 0 1px 0 var(--cap-highlight),
    var(--cap-shadow);
  color: var(--st-key-fg);
  font-family: var(--st-font-family);
  font-size: var(--keycap-symbol-size);
  font-weight: var(--st-key-weight, 500);
  line-height: 1;
  opacity: max(
    var(--st-hud-age-min-opacity, 0.36),
    calc(1 - var(--age, 0) * var(--st-hud-age-fade-step, 0.11))
  );
  transition:
    opacity 180ms var(--ease-out),
    box-shadow 180ms ease,
    min-width 180ms var(--ease-out),
    height 180ms var(--ease-out);
}

.hud-keycap--chord-start {
  margin-left: 8px;
}

.hud-keycap--modifier {
  --cap-border: var(--st-key-mod-border);
  --cap-highlight: var(--st-key-mod-highlight);
  --cap-shadow: var(--st-key-mod-shadow);
  background: var(--st-key-mod-bg);
  color: var(--st-key-mod-fg);
}

.hud-keycap--action,
.hud-keycap--function {
  --cap-border: var(--st-key-act-border);
  --cap-highlight: var(--st-key-act-highlight);
  --cap-shadow: var(--st-key-act-shadow);
  background: var(--st-key-act-bg);
  color: var(--st-key-act-fg);
}

.hud-keycap--function {
  font-variant-numeric: tabular-nums;
}

.hud-keycap--latest {
  box-shadow:
    inset 0 0 0 1px var(--st-key-latest-border),
    inset 0 1px 0 var(--cap-highlight),
    var(--cap-shadow),
    var(--st-key-latest-glow);
}

.hud-keycap--word {
  font-size: var(--keycap-word-size);
  letter-spacing: var(--st-key-word-spacing, 0.01em);
}

.hud-keycap--wide {
  min-width: var(--keycap-wide-min);
}

.hud-keycap-text {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

/* Repeat badge (×N) */
.hud-keycap-badge {
  position: absolute;
  top: -6px;
  right: -6px;
  z-index: 2;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: var(--badge-height);
  height: var(--badge-height);
  padding-inline: 4.5px;
  border-radius: 999px;
  background: var(--st-key-badge-bg);
  color: var(--st-key-badge-fg);
  box-shadow:
    0 0 0 1px var(--st-key-badge-border),
    0 1px 4px rgba(0, 0, 0, 0.3);
  font-size: var(--badge-font-size);
  font-weight: 700;
  font-variant-numeric: tabular-nums;
  line-height: 1;
  letter-spacing: -0.01em;
  pointer-events: none;
  animation: hud-badge-pulse 170ms var(--ease-out);
}

.live-hud--static .hud-keycap-badge {
  animation: none;
}

@keyframes hud-badge-pulse {
  from {
    transform: scale(1.18);
  }
  to {
    transform: scale(1);
  }
}

/* Transitions */
.hud-cap-move {
  transition: transform 220ms var(--ease-out);
}

.hud-cap-enter-active {
  transition:
    transform 200ms var(--ease-out),
    opacity 170ms var(--ease-out);
}

.hud-cap-leave-active {
  transition:
    transform 150ms var(--ease-out),
    opacity 140ms var(--ease-out);
}

.hud-cap-enter-from {
  opacity: 0;
  transform: translateY(5px) scale(0.92);
}

.hud-cap-leave-to {
  opacity: 0;
  transform: translateX(-6px) scale(0.92);
}

.hud-idle-message {
  position: absolute;
  inset: 0;
  display: flex;
  align-items: center;
  justify-content: center;
  margin: 0;
  padding-inline: 44px;
  color: var(--st-hud-message-fg);
  font-size: 13px;
  font-weight: 500;
  pointer-events: none;
}

.hud-idle-enter-active,
.hud-idle-leave-active {
  transition: opacity 160ms ease;
}

.hud-idle-enter-from,
.hud-idle-leave-to {
  opacity: 0;
}

@media (max-width: 640px) {
  .live-hud,
  .live-hud[data-hud-size="medium"] {
    min-width: 0;
    width: auto;
    padding: 8px 10px 8px 8px;
    --hud-keycap: 38px;
    --hud-gap: 5px;
    --hud-hide-slot: 20px;
    --hud-height: 60px;
    --keycap-symbol-size: 16px;
    --keycap-word-size: 10.5px;
    --keycap-pad-x: 8px;
    --keycap-wide-min: 62px;
    --badge-height: 16px;
    --badge-font-size: 9.5px;
  }

  .live-hud[data-hud-size="compact"] {
    --hud-keycap: 32px;
    --hud-gap: 4px;
    --hud-height: 52px;
    --keycap-symbol-size: 14.5px;
    --keycap-word-size: 9.5px;
    --keycap-pad-x: 6px;
  }

  .live-hud[data-hud-size="large"] {
    --hud-keycap: 44px;
    --hud-gap: 6px;
    --hud-height: 68px;
    --keycap-symbol-size: 18px;
    --keycap-word-size: 12px;
    --keycap-pad-x: 10px;
  }

  .hud-keycap--chord-start {
    margin-left: 3px;
  }

  .hud-keys {
    overflow-x: auto;
    justify-content: flex-start;
    padding: 7px 4px 4px 2px;
  }

  .hud-keys-row {
    padding-right: 8px;
  }
}
</style>
