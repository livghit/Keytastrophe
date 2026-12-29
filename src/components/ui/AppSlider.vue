<script setup lang="ts">
import { computed } from "vue";

interface Props {
  modelValue: number;
  min: number;
  max: number;
  step?: number;
  id?: string;
  disabled?: boolean;
  label?: string;
  formatValue?: (value: number) => string;
  readoutWidth?: string;
}

const props = withDefaults(defineProps<Props>(), {
  step: 1,
  disabled: false,
  readoutWidth: "52px",
});

const emit = defineEmits<{
  "update:modelValue": [value: number];
  commit: [value: number];
}>();

const progressPercent = computed(() => {
  const span = props.max - props.min;
  if (span <= 0) {
    return 0;
  }
  const ratio = (props.modelValue - props.min) / span;
  return Math.max(0, Math.min(100, ratio * 100));
});

const formattedValue = computed(() =>
  props.formatValue ? props.formatValue(props.modelValue) : String(props.modelValue),
);

function parseValue(event: Event): number {
  const input = event.target as HTMLInputElement;
  return Number(input.value);
}

function onInput(event: Event) {
  emit("update:modelValue", parseValue(event));
}

function onChange(event: Event) {
  const next = parseValue(event);
  emit("update:modelValue", next);
  emit("commit", next);
}
</script>

<template>
  <div class="app-slider" :class="{ 'is-disabled': disabled }">
    <div class="app-slider-track-wrap">
      <input
        :id="id"
        type="range"
        class="app-slider-input"
        :min="min"
        :max="max"
        :step="step"
        :value="modelValue"
        :disabled="disabled"
        :aria-label="label"
        :aria-valuetext="formattedValue"
        :style="{ '--slider-pct': `${progressPercent}%` }"
        @input="onInput"
        @change="onChange"
      />
    </div>
    <output
      class="app-slider-readout"
      :for="id"
      :style="{ minWidth: readoutWidth }"
    >
      {{ formattedValue }}
    </output>
  </div>
</template>

<style scoped>
.app-slider {
  --ease-out: cubic-bezier(0.23, 1, 0.32, 1);

  display: inline-flex;
  align-items: center;
  gap: 10px;
  min-width: 190px;
}

.app-slider.is-disabled {
  opacity: 0.48;
}

.app-slider-track-wrap {
  position: relative;
  display: flex;
  flex: 1;
  align-items: center;
  height: 24px;
}

.app-slider-input {
  width: 100%;
  height: 5px;
  margin: 0;
  border-radius: 999px;
  background: linear-gradient(
    to right,
    var(--st-ui-accent) 0%,
    var(--st-ui-accent) var(--slider-pct, 0%),
    var(--st-ui-switch-off-bg) var(--slider-pct, 0%),
    var(--st-ui-switch-off-bg) 100%
  );
  appearance: none;
  -webkit-appearance: none;
  cursor: pointer;
}

.app-slider-input:disabled {
  cursor: not-allowed;
}

.app-slider-input:focus-visible {
  outline: 2px solid var(--st-ui-focus-ring);
  outline-offset: 4px;
  border-radius: 999px;
}

.app-slider-input::-webkit-slider-thumb {
  width: 16px;
  height: 16px;
  border: 1.5px solid color-mix(in srgb, var(--st-ui-accent) 65%, var(--st-ui-control-border));
  border-radius: 999px;
  background-color: var(--st-ui-switch-thumb);
  box-shadow: 0 1px 3px rgba(0, 0, 0, 0.28);
  appearance: none;
  -webkit-appearance: none;
  cursor: grab;
  transition:
    transform 130ms var(--ease-out),
    box-shadow 130ms ease;
}

.app-slider-input:active:not(:disabled)::-webkit-slider-thumb {
  transform: scale(1.1);
  cursor: grabbing;
  box-shadow:
    0 1px 4px rgba(0, 0, 0, 0.34),
    0 0 0 4px color-mix(in srgb, var(--st-ui-accent) 20%, transparent);
}

.app-slider-input::-moz-range-thumb {
  width: 16px;
  height: 16px;
  border: 1.5px solid color-mix(in srgb, var(--st-ui-accent) 65%, var(--st-ui-control-border));
  border-radius: 999px;
  background-color: var(--st-ui-switch-thumb);
  box-shadow: 0 1px 3px rgba(0, 0, 0, 0.28);
  cursor: grab;
  transition:
    transform 130ms var(--ease-out),
    box-shadow 130ms ease;
}

.app-slider-input:active:not(:disabled)::-moz-range-thumb {
  transform: scale(1.1);
  cursor: grabbing;
}

.app-slider-readout {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  height: 24px;
  padding: 0 8px;
  border: 1px solid var(--st-ui-border);
  border-radius: 6px;
  background-color: var(--st-ui-surface);
  color: var(--st-ui-fg);
  font-size: 11.5px;
  font-weight: 600;
  font-variant-numeric: tabular-nums;
  line-height: 1;
  text-align: center;
}
</style>
