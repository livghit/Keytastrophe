<script setup lang="ts">
interface Props {
  modelValue: boolean;
  id?: string;
  disabled?: boolean;
  busy?: boolean;
}

const props = withDefaults(defineProps<Props>(), {
  disabled: false,
  busy: false,
});

const emit = defineEmits<{
  "update:modelValue": [value: boolean];
}>();

function toggle() {
  if (props.disabled || props.busy) {
    return;
  }
  emit("update:modelValue", !props.modelValue);
}
</script>

<template>
  <button
    :id="id"
    type="button"
    role="switch"
    class="app-switch"
    :class="{
      'is-checked': modelValue,
      'is-busy': busy,
    }"
    :aria-checked="modelValue"
    :aria-busy="busy || undefined"
    :disabled="disabled || busy"
    @click="toggle"
  >
    <span class="app-switch-thumb" aria-hidden="true" />
  </button>
</template>

<style scoped>
.app-switch {
  --switch-w: 38px;
  --switch-h: 22px;
  --thumb-size: 18px;
  --thumb-inset: 2px;
  --ease-out: cubic-bezier(0.23, 1, 0.32, 1);

  position: relative;
  display: inline-flex;
  flex: none;
  align-items: center;
  width: var(--switch-w);
  height: var(--switch-h);
  padding: var(--thumb-inset);
  border: 0;
  border-radius: 999px;
  background-color: var(--st-ui-switch-off-bg);
  cursor: pointer;
  transition:
    background-color 180ms var(--ease-out),
    opacity 140ms ease,
    transform 120ms var(--ease-out);
}

.app-switch.is-checked {
  background-color: var(--st-ui-accent);
}

.app-switch:active:not(:disabled) {
  transform: scale(0.96);
}

.app-switch:active:not(:disabled) .app-switch-thumb {
  width: 21px;
}

.app-switch.is-checked:active:not(:disabled) .app-switch-thumb {
  transform: translateX(calc(var(--switch-w) - 21px - var(--thumb-inset) * 2));
}

.app-switch:disabled {
  opacity: 0.48;
  cursor: not-allowed;
}

.app-switch.is-busy {
  cursor: progress;
}

.app-switch:focus-visible {
  outline: 2px solid var(--st-ui-focus-ring);
  outline-offset: 2px;
}

.app-switch-thumb {
  display: block;
  width: var(--thumb-size);
  height: var(--thumb-size);
  border-radius: 999px;
  background-color: var(--st-ui-switch-thumb);
  box-shadow:
    0 1px 2px rgba(0, 0, 0, 0.24),
    0 0 0 0.5px rgba(0, 0, 0, 0.08);
  transform: translateX(0);
  transition:
    transform 180ms var(--ease-out),
    width 140ms var(--ease-out);
  will-change: transform;
}

.app-switch.is-checked .app-switch-thumb {
  transform: translateX(calc(var(--switch-w) - var(--thumb-size) - var(--thumb-inset) * 2));
}
</style>
