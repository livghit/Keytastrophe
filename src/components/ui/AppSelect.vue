<script setup lang="ts" generic="T extends string | number">
export interface SelectOption<V extends string | number = string | number> {
  value: V;
  label: string;
  disabled?: boolean;
}

interface Props {
  modelValue: T;
  options: readonly SelectOption<T>[];
  id?: string;
  disabled?: boolean;
  label?: string;
  size?: "sm" | "md";
}

const props = withDefaults(defineProps<Props>(), {
  disabled: false,
  size: "md",
});

const emit = defineEmits<{
  "update:modelValue": [value: T];
}>();

function onChange(event: Event) {
  const select = event.target as HTMLSelectElement;
  const matched = props.options.find(
    (option) => String(option.value) === select.value,
  );
  if (matched !== undefined) {
    emit("update:modelValue", matched.value);
    return;
  }
  emit("update:modelValue", select.value as T);
}
</script>

<template>
  <div
    class="app-select-wrap"
    :class="[`app-select-wrap--${size}`, { 'is-disabled': disabled }]"
  >
    <select
      :id="id"
      class="app-select"
      :value="String(modelValue)"
      :disabled="disabled"
      :aria-label="label"
      @change="onChange"
    >
      <option
        v-for="option in options"
        :key="String(option.value)"
        :value="String(option.value)"
        :disabled="option.disabled"
      >
        {{ option.label }}
      </option>
    </select>
    <svg
      class="app-select-chevron"
      viewBox="0 0 16 16"
      fill="none"
      aria-hidden="true"
    >
      <path
        d="M4.25 6.25L8 10L11.75 6.25"
        stroke="currentColor"
        stroke-width="1.6"
        stroke-linecap="round"
        stroke-linejoin="round"
      />
    </svg>
  </div>
</template>

<style scoped>
.app-select-wrap {
  --ease-out: cubic-bezier(0.23, 1, 0.32, 1);

  position: relative;
  display: inline-flex;
  align-items: center;
  min-width: 132px;
}

.app-select {
  width: 100%;
  height: 32px;
  padding: 0 30px 0 10px;
  border: 1px solid var(--st-ui-control-border);
  border-radius: 8px;
  background-color: var(--st-ui-control-bg);
  color: var(--st-ui-control-fg);
  font-size: 12.5px;
  font-weight: 500;
  line-height: 1;
  appearance: none;
  -webkit-appearance: none;
  cursor: pointer;
  transition:
    background-color 140ms ease,
    border-color 140ms ease,
    box-shadow 140ms var(--ease-out);
}

.app-select-wrap--sm .app-select {
  height: 28px;
  padding: 0 26px 0 9px;
  border-radius: 7px;
  font-size: 12px;
}

@media (hover: hover) and (pointer: fine) {
  .app-select:hover:not(:disabled) {
    background-color: var(--st-ui-control-bg-hover);
    border-color: color-mix(in srgb, var(--st-ui-fg-muted) 45%, var(--st-ui-control-border));
  }
}

.app-select:focus-visible {
  outline: 2px solid var(--st-ui-focus-ring);
  outline-offset: 2px;
  border-color: var(--st-ui-focus-ring);
}

.app-select:disabled {
  opacity: 0.48;
  cursor: not-allowed;
}

.app-select option {
  background-color: var(--st-ui-window-bg);
  color: var(--st-ui-fg);
}

.app-select-chevron {
  position: absolute;
  right: 8px;
  width: 14px;
  height: 14px;
  color: var(--st-ui-fg-muted);
  pointer-events: none;
  transition: color 140ms ease;
}

.app-select-wrap:not(.is-disabled):hover .app-select-chevron {
  color: var(--st-ui-fg);
}

.app-select-wrap.is-disabled .app-select-chevron {
  opacity: 0.48;
}
</style>
