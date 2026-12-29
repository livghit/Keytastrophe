<script setup lang="ts" generic="T extends string | number">
import { ref } from "vue";

export interface SegmentedOption<V extends string | number = string | number> {
  value: V;
  label: string;
  count?: number;
  disabled?: boolean;
}

interface Props {
  modelValue: T;
  options: readonly SegmentedOption<T>[];
  label?: string;
  disabled?: boolean;
  size?: "sm" | "md";
  block?: boolean;
}

const props = withDefaults(defineProps<Props>(), {
  disabled: false,
  size: "md",
  block: false,
});

const emit = defineEmits<{
  "update:modelValue": [value: T];
}>();

const buttonRefs = ref<HTMLButtonElement[]>([]);

function setButtonRef(el: unknown, index: number) {
  if (el instanceof HTMLButtonElement) {
    buttonRefs.value[index] = el;
  }
}

function select(option: SegmentedOption<T>) {
  if (props.disabled || option.disabled || option.value === props.modelValue) {
    return;
  }
  emit("update:modelValue", option.value);
}

function onKeydown(event: KeyboardEvent, index: number) {
  if (props.disabled) {
    return;
  }

  let step = 0;
  if (event.key === "ArrowRight" || event.key === "ArrowDown") {
    step = 1;
  } else if (event.key === "ArrowLeft" || event.key === "ArrowUp") {
    step = -1;
  } else if (event.key === "Home") {
    step = -index;
  } else if (event.key === "End") {
    step = props.options.length - 1 - index;
  } else {
    return;
  }

  event.preventDefault();
  const total = props.options.length;
  if (total === 0) {
    return;
  }

  let next = (index + step + total) % total;
  for (let i = 0; i < total; i += 1) {
    const candidate = props.options[next];
    if (candidate && !candidate.disabled) {
      emit("update:modelValue", candidate.value);
      buttonRefs.value[next]?.focus();
      return;
    }
    next = (next + (step >= 0 ? 1 : -1) + total) % total;
  }
}
</script>

<template>
  <div
    class="app-segmented"
    :class="[
      `app-segmented--${size}`,
      {
        'app-segmented--block': block,
        'is-disabled': disabled,
      },
    ]"
    role="radiogroup"
    :aria-label="label"
  >
    <button
      v-for="(option, index) in options"
      :key="String(option.value)"
      :ref="(el) => setButtonRef(el, index)"
      type="button"
      role="radio"
      class="app-segmented-item"
      :class="{ 'is-active': option.value === modelValue }"
      :aria-checked="option.value === modelValue"
      :tabindex="option.value === modelValue ? 0 : -1"
      :disabled="disabled || option.disabled"
      @click="select(option)"
      @keydown="onKeydown($event, index)"
    >
      <span class="app-segmented-label">{{ option.label }}</span>
      <span
        v-if="option.count !== undefined"
        class="app-segmented-count"
      >{{ option.count }}</span>
    </button>
  </div>
</template>

<style scoped>
.app-segmented {
  --ease-out: cubic-bezier(0.23, 1, 0.32, 1);

  display: inline-flex;
  align-items: center;
  gap: 2px;
  padding: 3px;
  border: 1px solid var(--st-ui-border);
  border-radius: 9px;
  background-color: var(--st-ui-surface);
}

.app-segmented--block {
  display: flex;
  width: 100%;
}

.app-segmented--block .app-segmented-item {
  flex: 1;
}

.app-segmented.is-disabled {
  opacity: 0.5;
}

.app-segmented-item {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 5px;
  height: 26px;
  padding: 0 10px;
  border: 1px solid transparent;
  border-radius: 6.5px;
  background-color: transparent;
  color: var(--st-ui-fg-muted);
  font-size: 12px;
  font-weight: 500;
  line-height: 1;
  white-space: nowrap;
  cursor: pointer;
  transition:
    background-color 150ms var(--ease-out),
    color 150ms ease,
    border-color 150ms ease,
    box-shadow 150ms var(--ease-out),
    transform 110ms var(--ease-out);
}

.app-segmented--sm .app-segmented-item {
  height: 24px;
  padding: 0 8px;
  font-size: 11.5px;
}

@media (hover: hover) and (pointer: fine) {
  .app-segmented-item:hover:not(:disabled):not(.is-active) {
    color: var(--st-ui-fg);
    background-color: var(--st-ui-surface-hover);
  }
}

.app-segmented-item.is-active {
  background-color: var(--st-ui-control-bg);
  border-color: var(--st-ui-control-border);
  color: var(--st-ui-fg);
  font-weight: 600;
  box-shadow:
    0 1px 2px rgba(0, 0, 0, 0.14),
    0 0 0 0.5px color-mix(in srgb, var(--st-ui-border) 60%, transparent);
}

.app-segmented-item:active:not(:disabled) {
  transform: scale(0.98);
}

.app-segmented-item:disabled {
  cursor: not-allowed;
}

.app-segmented-item:focus-visible {
  outline: 2px solid var(--st-ui-focus-ring);
  outline-offset: 1px;
}

.app-segmented-count {
  padding: 1px 5px;
  border-radius: 999px;
  background-color: var(--st-ui-surface-hover);
  color: var(--st-ui-fg-muted);
  font-size: 10.5px;
  font-weight: 600;
  font-variant-numeric: tabular-nums;
}

.app-segmented-item.is-active .app-segmented-count {
  background-color: color-mix(in srgb, var(--st-ui-accent) 16%, transparent);
  color: var(--st-ui-accent);
}
</style>
