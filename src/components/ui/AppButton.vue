<script setup lang="ts">
export type ButtonVariant = "primary" | "secondary" | "ghost" | "danger";
export type ButtonSize = "sm" | "md";

interface Props {
  variant?: ButtonVariant;
  size?: ButtonSize;
  type?: "button" | "submit" | "reset";
  disabled?: boolean;
  loading?: boolean;
}

withDefaults(defineProps<Props>(), {
  variant: "secondary",
  size: "md",
  type: "button",
  disabled: false,
  loading: false,
});
</script>

<template>
  <button
    :type="type"
    class="app-button"
    :class="[
      `app-button--${variant}`,
      `app-button--${size}`,
      { 'is-loading': loading },
    ]"
    :disabled="disabled || loading"
    :aria-busy="loading || undefined"
  >
    <span v-if="loading" class="app-button-spinner" aria-hidden="true" />
    <span class="app-button-content">
      <slot />
    </span>
  </button>
</template>

<style scoped>
.app-button {
  --ease-out: cubic-bezier(0.23, 1, 0.32, 1);

  position: relative;
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  gap: 6px;
  border: 1px solid transparent;
  border-radius: 8px;
  font-weight: 500;
  line-height: 1;
  white-space: nowrap;
  cursor: pointer;
  user-select: none;
  transition:
    transform 120ms var(--ease-out),
    background-color 140ms ease,
    border-color 140ms ease,
    color 140ms ease,
    opacity 140ms ease;
}

.app-button--md {
  height: 32px;
  padding: 0 12px;
  font-size: 12.5px;
}

.app-button--sm {
  height: 27px;
  padding: 0 9px;
  border-radius: 7px;
  font-size: 11.5px;
}

.app-button:active:not(:disabled) {
  transform: scale(0.98);
}

.app-button:disabled {
  opacity: 0.48;
  cursor: not-allowed;
}

.app-button.is-loading {
  cursor: progress;
}

.app-button:focus-visible {
  outline: 2px solid var(--st-ui-focus-ring);
  outline-offset: 2px;
}

/* Primary */
.app-button--primary {
  background-color: var(--st-ui-accent);
  color: var(--st-ui-accent-fg);
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.16);
}

@media (hover: hover) and (pointer: fine) {
  .app-button--primary:hover:not(:disabled) {
    filter: brightness(1.07);
  }
}

/* Secondary */
.app-button--secondary {
  background-color: var(--st-ui-control-bg);
  border-color: var(--st-ui-control-border);
  color: var(--st-ui-control-fg);
}

@media (hover: hover) and (pointer: fine) {
  .app-button--secondary:hover:not(:disabled) {
    background-color: var(--st-ui-control-bg-hover);
  }
}

/* Ghost */
.app-button--ghost {
  background-color: transparent;
  color: var(--st-ui-fg-muted);
}

@media (hover: hover) and (pointer: fine) {
  .app-button--ghost:hover:not(:disabled) {
    background-color: var(--st-ui-surface-hover);
    color: var(--st-ui-fg);
  }
}

/* Danger */
.app-button--danger {
  background-color: var(--st-ui-danger);
  color: var(--st-ui-danger-fg);
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.18);
}

@media (hover: hover) and (pointer: fine) {
  .app-button--danger:hover:not(:disabled) {
    filter: brightness(1.07);
  }
}

.app-button-content {
  display: inline-flex;
  align-items: center;
  gap: 5px;
}

.app-button-spinner {
  width: 12px;
  height: 12px;
  border: 1.75px solid currentColor;
  border-right-color: transparent;
  border-radius: 50%;
  animation: app-button-spin 650ms linear infinite;
}

@keyframes app-button-spin {
  to {
    transform: rotate(360deg);
  }
}
</style>
