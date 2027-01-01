<script setup lang="ts">
import { computed, ref } from "vue";
import { buildDisplayKeycaps, type RawStrokeEvent } from "../keyMap";
import { findShowcaseTheme, surfaceModeLabel, type ThemeEntry } from "../themes";
import LiveHudBar from "./LiveHudBar.vue";
import PlaygroundSection from "./PlaygroundSection.vue";

const markUrl = "./keytastrophe-mark.png";

interface Props {
  mode: "hud-strip" | "playground";
}

defineProps<Props>();

const playgroundThemeId = ref("glass-dark");

interface ShowcaseSpec {
  themeId: string;
  backdrop: "dark" | "light";
  labelStyle: "symbols" | "text";
  strokes: { raw: string; chordGroup: number }[];
}

const STRIP_SPECS: readonly ShowcaseSpec[] = [
  {
    themeId: "glass-dark",
    backdrop: "dark",
    labelStyle: "symbols",
    strokes: [
      { raw: "Command", chordGroup: 1 },
      { raw: "Shift", chordGroup: 1 },
      { raw: "P", chordGroup: 1 },
      { raw: "Return", chordGroup: 2 },
      { raw: "Delete", chordGroup: 3 },
      { raw: "Delete", chordGroup: 3 },
      { raw: "Delete", chordGroup: 3 },
    ],
  },
  {
    themeId: "glass-light",
    backdrop: "light",
    labelStyle: "symbols",
    strokes: [
      { raw: "Option", chordGroup: 1 },
      { raw: "Command", chordGroup: 1 },
      { raw: "I", chordGroup: 1 },
      { raw: "Tab", chordGroup: 2 },
      { raw: "F12", chordGroup: 3 },
    ],
  },
  {
    themeId: "catppuccin-mocha",
    backdrop: "dark",
    labelStyle: "symbols",
    strokes: [
      { raw: "Command", chordGroup: 1 },
      { raw: "C", chordGroup: 1 },
      { raw: "Command", chordGroup: 2 },
      { raw: "V", chordGroup: 2 },
      { raw: "Return", chordGroup: 3 },
    ],
  },
  {
    themeId: "tokyo-night",
    backdrop: "dark",
    labelStyle: "symbols",
    strokes: [
      { raw: "Control", chordGroup: 1 },
      { raw: "Shift", chordGroup: 1 },
      { raw: "T", chordGroup: 1 },
      { raw: "Up", chordGroup: 2 },
      { raw: "Up", chordGroup: 2 },
      { raw: "Up", chordGroup: 2 },
      { raw: "Up", chordGroup: 2 },
      { raw: "Escape", chordGroup: 3 },
    ],
  },
  {
    themeId: "dracula",
    backdrop: "dark",
    labelStyle: "symbols",
    strokes: [
      { raw: "Command", chordGroup: 1 },
      { raw: "Shift", chordGroup: 1 },
      { raw: "K", chordGroup: 1 },
      { raw: "Space", chordGroup: 2 },
      { raw: "Delete", chordGroup: 3 },
      { raw: "Delete", chordGroup: 3 },
    ],
  },
  {
    themeId: "rose-pine-dawn",
    backdrop: "light",
    labelStyle: "text",
    strokes: [
      { raw: "Command", chordGroup: 1 },
      { raw: "Shift", chordGroup: 1 },
      { raw: "S", chordGroup: 1 },
      { raw: "Return", chordGroup: 2 },
    ],
  },
];

const stripCards = computed(() => {
  const baseTime = 1_700_000_000_000;
  return STRIP_SPECS.map((spec, idx) => {
    const entry: ThemeEntry = findShowcaseTheme(spec.themeId);
    const events: RawStrokeEvent[] = spec.strokes.map((s, sIdx) => ({
      id: idx * 100 + sIdx,
      raw: s.raw,
      timestamp: baseTime + sIdx * 60,
      chordGroup: s.chordGroup,
    }));
    const keycaps = buildDisplayKeycaps(events, {
      maxKeys: 6,
      collapseRepeats: true,
      labelStyle: spec.labelStyle,
      platform: "macos",
    });
    return {
      entry,
      backdrop: spec.backdrop,
      labelStyle: spec.labelStyle,
      keycaps,
    };
  });
});
</script>

<template>
  <!-- Studio multi-theme HUD showcase card for assets/screenshots/hud-themes.png -->
  <main v-if="mode === 'hud-strip'" class="capture-canvas capture-canvas--strip">
    <div class="strip-frame">
      <header class="strip-header">
        <div class="strip-brand">
          <img :src="markUrl" alt="" class="strip-mark" />
          <div>
            <h1 class="strip-title">Keytastrophe</h1>
            <p class="strip-sub">
              Native macOS Liquid Glass + 20 single-file JSON themes
            </p>
          </div>
        </div>
        <div class="strip-meta">
          <span class="strip-pill">macOS 12+</span>
          <span class="strip-pill">Zero Telemetry</span>
          <span class="strip-pill">MIT</span>
        </div>
      </header>

      <div class="strip-grid">
        <article
          v-for="card in stripCards"
          :key="card.entry.definition.id"
          class="strip-card"
          :class="`strip-card--${card.backdrop}`"
        >
          <div class="strip-card-bg" aria-hidden="true" />
          <div class="strip-card-top">
            <div class="strip-card-id">
              <span class="strip-card-name">{{ card.entry.definition.name }}</span>
              <span class="strip-card-badge">
                {{ surfaceModeLabel(card.entry.resolved.hud.surfaceMode) }}
              </span>
              <span
                v-if="card.labelStyle === 'text'"
                class="strip-card-badge"
              >
                Text labels
              </span>
            </div>
            <div class="strip-card-dots" aria-hidden="true">
              <span :style="{ background: card.entry.definition.palette.bg }" />
              <span :style="{ background: card.entry.definition.palette.surface }" />
              <span :style="{ background: card.entry.definition.palette.accent }" />
              <span :style="{ background: card.entry.definition.palette.accentSecondary }" />
            </div>
          </div>

          <div class="strip-card-stage">
            <LiveHudBar
              :theme="card.entry.resolved"
              :keycaps="card.keycaps"
              hud-size="medium"
              :show-clear-control="false"
              :static-render="true"
            />
          </div>
        </article>
      </div>
    </div>
  </main>

  <!-- Studio-framed Playground + 20-Theme Gallery for assets/screenshots/settings-gallery.png -->
  <main v-else class="capture-canvas capture-canvas--playground">
    <div class="playground-frame">
      <PlaygroundSection
        v-model:active-theme-id="playgroundThemeId"
        :capture-mode="true"
      />
    </div>
  </main>
</template>

<style scoped>
.capture-canvas {
  min-height: 100vh;
  display: flex;
  align-items: center;
  justify-content: center;
  background:
    radial-gradient(ellipse 72% 62% at 14% 12%, rgba(56, 189, 248, 0.14), transparent 55%),
    radial-gradient(ellipse 64% 58% at 88% 88%, rgba(245, 158, 11, 0.11), transparent 55%),
    #0b0d12;
  padding: 28px;
}

.strip-frame {
  width: 100%;
  max-width: 1224px;
}

.strip-header {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 16px;
  margin-bottom: 18px;
  padding-inline: 2px;
}

.strip-brand {
  display: flex;
  align-items: center;
  gap: 12px;
}

.strip-mark {
  width: 38px;
  height: 38px;
  border-radius: 9px;
  object-fit: cover;
  box-shadow: 0 4px 14px rgba(0, 0, 0, 0.45);
}

.strip-title {
  margin: 0;
  font-size: 20px;
  font-weight: 700;
  letter-spacing: -0.025em;
  color: var(--ink-primary);
  line-height: 1.15;
}

.strip-sub {
  margin: 2px 0 0;
  font-size: 13px;
  color: var(--ink-secondary);
}

.strip-meta {
  display: flex;
  align-items: center;
  gap: 8px;
}

.strip-pill {
  padding: 4px 10px;
  border: 1px solid var(--surface-hairline);
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.04);
  font-size: 12px;
  font-weight: 500;
  color: var(--ink-secondary);
}

.strip-grid {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 16px;
}

.strip-card {
  position: relative;
  display: flex;
  flex-direction: column;
  justify-content: space-between;
  min-height: 196px;
  padding: 14px 18px 20px;
  border-radius: 16px;
  overflow: hidden;
  isolation: isolate;
}

.strip-card--dark {
  border: 1px solid rgba(255, 255, 255, 0.1);
}

.strip-card--light {
  border: 1px solid rgba(255, 255, 255, 0.22);
}

.strip-card-bg {
  position: absolute;
  inset: 0;
  z-index: -1;
}

.strip-card--dark .strip-card-bg {
  background:
    radial-gradient(ellipse 68% 68% at 16% 20%, rgba(56, 189, 248, 0.26), transparent 62%),
    radial-gradient(ellipse 56% 62% at 86% 28%, rgba(245, 158, 11, 0.16), transparent 58%),
    radial-gradient(ellipse 62% 62% at 52% 94%, rgba(129, 140, 248, 0.26), transparent 58%),
    linear-gradient(150deg, #0d111a 0%, #151b2b 54%, #101521 100%);
}

.strip-card--dark .strip-card-bg::after {
  position: absolute;
  inset: 0;
  background-image: radial-gradient(rgba(255, 255, 255, 0.085) 1px, transparent 1px);
  background-size: 18px 18px;
  content: "";
}

.strip-card--light .strip-card-bg {
  background:
    radial-gradient(ellipse 66% 66% at 16% 22%, rgba(96, 165, 250, 0.4), transparent 62%),
    radial-gradient(ellipse 56% 58% at 84% 24%, rgba(251, 191, 36, 0.24), transparent 58%),
    radial-gradient(ellipse 64% 58% at 52% 92%, rgba(244, 180, 218, 0.34), transparent 58%),
    linear-gradient(150deg, #e7eef8 0%, #f5f7fc 52%, #e4ebf6 100%);
}

.strip-card--light .strip-card-bg::after {
  position: absolute;
  inset: 0;
  background-image: radial-gradient(rgba(15, 23, 42, 0.07) 1px, transparent 1px);
  background-size: 18px 18px;
  content: "";
}

.strip-card-top {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
}

.strip-card-id {
  display: flex;
  align-items: center;
  gap: 8px;
}

.strip-card-name {
  font-size: 13px;
  font-weight: 600;
  letter-spacing: -0.01em;
}

.strip-card--dark .strip-card-name {
  color: rgba(255, 255, 255, 0.92);
}

.strip-card--light .strip-card-name {
  color: rgba(15, 23, 42, 0.88);
}

.strip-card-badge {
  padding: 2px 8px;
  border-radius: 999px;
  font-size: 11px;
  font-weight: 500;
}

.strip-card--dark .strip-card-badge {
  background: rgba(255, 255, 255, 0.11);
  color: rgba(255, 255, 255, 0.78);
  border: 1px solid rgba(255, 255, 255, 0.1);
}

.strip-card--light .strip-card-badge {
  background: rgba(15, 23, 42, 0.07);
  color: rgba(15, 23, 42, 0.72);
  border: 1px solid rgba(15, 23, 42, 0.08);
}

.strip-card-dots {
  display: flex;
  align-items: center;
  gap: 4px;
}

.strip-card-dots span {
  width: 9px;
  height: 9px;
  border-radius: 50%;
  box-shadow: inset 0 0 0 0.75px rgba(255, 255, 255, 0.28);
}

.strip-card--light .strip-card-dots span {
  box-shadow: inset 0 0 0 1px rgba(15, 23, 42, 0.24);
}

.strip-card-stage {
  display: flex;
  align-items: center;
  justify-content: center;
  padding-top: 18px;
}

.playground-frame {
  width: 100%;
  max-width: 1180px;
}
</style>
