import { createApp } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import HudWindow from "./HudWindow.vue";
import SettingsWindow from "./SettingsWindow.vue";
import { applyThemeToDocument } from "./themes/applyTheme";
import { getDefaultTheme } from "./themes/registry";
import type { PlatformName } from "./composables/useSettings";
import "./styles.css";

function detectPlatform(): PlatformName {
  const ua = navigator.userAgent;
  if (/Macintosh|Mac OS X/i.test(ua)) {
    return "macos";
  }
  if (/Windows/i.test(ua)) {
    return "windows";
  }
  return "linux";
}

// Both windows load this page; the window label picks what to render.
const isSettings = getCurrentWindow().label === "settings";
const root = document.documentElement;

root.dataset.window = isSettings ? "settings" : "hud";
root.dataset.platform = detectPlatform();
document.title = isSettings ? "Keytastrophe Settings" : "Keytastrophe";

// Apply default theme tokens before mounting to eliminate first-paint FOUC.
const initialAppearance = window.matchMedia("(prefers-color-scheme: dark)")
  .matches
  ? "dark"
  : "light";
applyThemeToDocument(getDefaultTheme(initialAppearance).resolved, {
  syncNativeSurface: false,
});

// Neither window has a use for the web view's context menu.
if (!import.meta.env.DEV) {
  window.addEventListener("contextmenu", (event) => event.preventDefault());
}

createApp(isSettings ? SettingsWindow : HudWindow).mount("#app");
