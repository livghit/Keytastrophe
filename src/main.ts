import { createApp } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import HudWindow from "./HudWindow.vue";
import SettingsWindow from "./SettingsWindow.vue";
import "./styles.css";

// Both windows load this page; the window label picks what to render.
const isSettings = getCurrentWindow().label === "settings";
const root = document.documentElement;

root.dataset.window = isSettings ? "settings" : "hud";
// macOS draws a native material behind the transparent floating window; other
// platforms get a painted surface instead (see HudWindow.vue).
root.dataset.platform = /Macintosh/.test(navigator.userAgent) ? "macos" : "other";

if (isSettings) {
  document.title = "Keytastrophe Settings";
}

// Neither window has a use for the web view's context menu.
if (!import.meta.env.DEV) {
  window.addEventListener("contextmenu", (event) => event.preventDefault());
}

createApp(isSettings ? SettingsWindow : HudWindow).mount("#app");
