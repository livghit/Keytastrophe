<script setup lang="ts">
import { nextTick, onMounted, ref, watch } from "vue";
import { getCurrentWindow, LogicalSize } from "@tauri-apps/api/window";
import { disable, enable, isEnabled } from "@tauri-apps/plugin-autostart";
import {
  DEFAULT_KEY_COUNT,
  KEY_COUNT_OPTIONS,
  settingsCommands,
  useSettings,
} from "./composables/useSettings";

const settings = useSettings();
const launchAtLogin = ref(false);
const launchAtLoginReady = ref(false);
const errorMessage = ref<string | null>(null);
const page = ref<HTMLElement | null>(null);
const appWindow = getCurrentWindow();

onMounted(async () => {
  try {
    launchAtLogin.value = await isEnabled();
    launchAtLoginReady.value = true;
  } catch (cause) {
    report("Couldn't check the login item", cause);
  }

  await revealWindow();
});

// An error line changes the page height.
watch(errorMessage, async () => {
  await nextTick();
  await fitWindowToPage();
});

/** The window opens hidden: size it to the page first, then show it. */
async function revealWindow() {
  await nextTick();
  await fitWindowToPage();
  try {
    await appWindow.center();
  } catch (cause) {
    console.error("Could not center the settings window:", cause);
  }
  // Show it even if sizing failed, so it never stays invisible.
  try {
    await appWindow.show();
    await appWindow.setFocus();
  } catch (cause) {
    console.error("Could not show the settings window:", cause);
  }
}

async function fitWindowToPage() {
  if (!page.value) {
    return;
  }

  const { width, height } = page.value.getBoundingClientRect();
  try {
    await appWindow.setSize(
      new LogicalSize(Math.ceil(width), Math.ceil(height)),
    );
  } catch (cause) {
    console.error("Could not size the settings window:", cause);
  }
}

function report(failure: string, cause: unknown) {
  errorMessage.value = `${failure}: ${cause}`;
  console.error(failure, cause);
}

/** Runs a change; on failure, puts the control back and explains why. */
async function attempt(
  action: () => Promise<unknown>,
  failure: string,
  revert: () => void,
) {
  try {
    await action();
    errorMessage.value = null;
  } catch (cause) {
    revert();
    report(failure, cause);
  }
}

function onToggleWindow(event: Event) {
  const input = event.target as HTMLInputElement;
  void attempt(
    () => settingsCommands.setWindowVisible(input.checked),
    "Couldn't show or hide the window",
    () => (input.checked = !input.checked),
  );
}

function onKeyCountChange(event: Event) {
  const select = event.target as HTMLSelectElement;
  void attempt(
    () => settingsCommands.setKeyCount(Number(select.value)),
    "Couldn't change the number of keys",
    () => (select.value = String(settings.value?.keyCount ?? DEFAULT_KEY_COUNT)),
  );
}

function onResetPosition() {
  void attempt(
    () => settingsCommands.resetWindowPosition(),
    "Couldn't move the window",
    () => {},
  );
}

function onTogglePause(event: Event) {
  const input = event.target as HTMLInputElement;
  void attempt(
    () => settingsCommands.setPaused(input.checked),
    "Couldn't change capture",
    () => (input.checked = !input.checked),
  );
}

function onToggleLaunchAtLogin(event: Event) {
  const input = event.target as HTMLInputElement;
  void attempt(
    async () => {
      await (input.checked ? enable() : disable());
      launchAtLogin.value = await isEnabled();
      // The OS has the final say; reflect it even if it disagreed.
      input.checked = launchAtLogin.value;
    },
    "Couldn't update the login item",
    () => (input.checked = launchAtLogin.value),
  );
}
</script>

<template>
  <main ref="page" class="settings">
    <section class="section" aria-labelledby="window-heading">
      <h2 id="window-heading">Floating Window</h2>
      <div class="group">
        <div class="row">
          <label for="show-window">Show window</label>
          <input
            id="show-window"
            type="checkbox"
            switch
            :checked="settings?.windowVisible ?? true"
            :disabled="!settings"
            @change="onToggleWindow"
          />
        </div>

        <div class="row">
          <label for="key-count">Keys shown</label>
          <select
            id="key-count"
            :value="settings?.keyCount ?? DEFAULT_KEY_COUNT"
            :disabled="!settings"
            @change="onKeyCountChange"
          >
            <option v-for="count in KEY_COUNT_OPTIONS" :key="count" :value="count">
              {{ count }}
            </option>
          </select>
        </div>

        <div class="row">
          <div class="row-label">
            <span>Position</span>
            <span class="row-detail">Drag the window to move it anywhere.</span>
          </div>
          <button type="button" @click="onResetPosition">
            Move to Bottom Center
          </button>
        </div>
      </div>
    </section>

    <section class="section" aria-labelledby="capture-heading">
      <h2 id="capture-heading">Capture</h2>
      <div class="group">
        <div class="row">
          <div class="row-label">
            <label for="pause-capture">Pause capture</label>
            <span id="pause-capture-detail" class="row-detail">
              Stops listening and clears the window. Use it before typing a
              password.
            </span>
          </div>
          <input
            id="pause-capture"
            type="checkbox"
            switch
            aria-describedby="pause-capture-detail"
            :checked="settings?.paused ?? false"
            :disabled="!settings"
            @change="onTogglePause"
          />
        </div>

        <div class="row">
          <label for="launch-at-login">Launch at login</label>
          <input
            id="launch-at-login"
            type="checkbox"
            switch
            :checked="launchAtLogin"
            :disabled="!launchAtLoginReady"
            @change="onToggleLaunchAtLogin"
          />
        </div>
      </div>
    </section>

    <p v-if="errorMessage" class="error" role="alert">{{ errorMessage }}</p>
  </main>
</template>

<style scoped>
/* A grouped form in the style of macOS System Settings. */
.settings {
  display: grid;
  gap: 20px;
  padding: 20px 20px 24px;
  font-size: 13px;
  line-height: 1.3;
}

.section {
  display: grid;
  gap: 8px;
}

h2 {
  margin: 0;
  padding-inline: 10px;
  font-size: 13px;
  font-weight: 600;
}

.group {
  border-radius: 10px;
  background: var(--group-bg);
  box-shadow: inset 0 0 0 1px var(--group-border);
}

.row {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  min-height: 40px;
  padding: 8px 12px;
}

/* Inset hairline between rows, like a grouped list. */
.row + .row::before {
  position: absolute;
  top: 0;
  right: 12px;
  left: 12px;
  height: 1px;
  background: var(--separator);
  content: "";
  transform: scaleY(0.5);
  transform-origin: top;
}

.row-label {
  display: grid;
  gap: 2px;
}

.row-detail {
  color: var(--label-secondary);
  font-size: 11px;
}

/* Native macOS controls: switch, pop-up button, push button. */
input[type="checkbox"],
select,
button {
  flex: none;
  margin: 0;
}

.error {
  margin: 0;
  padding-inline: 10px;
  color: var(--danger);
  font-size: 12px;
}
</style>
