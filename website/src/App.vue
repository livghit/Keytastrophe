<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import CaptureView from "./components/CaptureView.vue";
import PlaygroundSection from "./components/PlaygroundSection.vue";
import {
  DEFAULT_THEME_ID,
  findShowcaseTheme,
  formatCompactThemeSnippet,
} from "./themes";

const markUrl = "./keytastrophe-mark.png";

const RELEASES_URL = "https://github.com/livghit/Keytastrophe/releases/latest";
const REPO_URL = "https://github.com/livghit/Keytastrophe";
const GATEKEEPER_CMD = "xattr -cr /Applications/Keytastrophe.app";

type CaptureMode = "hud-strip" | "playground" | null;

function readCaptureMode(): CaptureMode {
  if (typeof window === "undefined") {
    return null;
  }
  const hash = window.location.hash;
  if (hash === "#capture=hud-strip") return "hud-strip";
  if (hash === "#capture=playground") return "playground";
  return null;
}

const captureMode = ref<CaptureMode>(readCaptureMode());
const activeThemeId = ref(DEFAULT_THEME_ID);
const copiedCmd = ref(false);
const copiedThemeJson = ref(false);

let cmdCopyTimer: number | null = null;
let jsonCopyTimer: number | null = null;

const activeTheme = computed(() => findShowcaseTheme(activeThemeId.value));
const activeThemeSnippet = computed(() =>
  formatCompactThemeSnippet(activeTheme.value.definition),
);

async function copyText(text: string): Promise<boolean> {
  try {
    if (navigator.clipboard && window.isSecureContext) {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch {
    // Fall back to execCommand below.
  }

  try {
    const area = document.createElement("textarea");
    area.value = text;
    area.setAttribute("readonly", "");
    area.style.position = "fixed";
    area.style.opacity = "0";
    document.body.appendChild(area);
    area.select();
    const ok = document.execCommand("copy");
    area.remove();
    return ok;
  } catch {
    return false;
  }
}

async function copyGatekeeperCmd(): Promise<void> {
  await copyText(GATEKEEPER_CMD);
  copiedCmd.value = true;
  if (cmdCopyTimer !== null) {
    window.clearTimeout(cmdCopyTimer);
  }
  cmdCopyTimer = window.setTimeout(() => {
    copiedCmd.value = false;
    cmdCopyTimer = null;
  }, 2200);
}

async function copyActiveThemeJson(): Promise<void> {
  await copyText(activeThemeSnippet.value);
  copiedThemeJson.value = true;
  if (jsonCopyTimer !== null) {
    window.clearTimeout(jsonCopyTimer);
  }
  jsonCopyTimer = window.setTimeout(() => {
    copiedThemeJson.value = false;
    jsonCopyTimer = null;
  }, 2200);
}

function onHashChange(): void {
  captureMode.value = readCaptureMode();
}

onMounted(() => {
  window.addEventListener("hashchange", onHashChange);
});

onBeforeUnmount(() => {
  window.removeEventListener("hashchange", onHashChange);
  if (cmdCopyTimer !== null) window.clearTimeout(cmdCopyTimer);
  if (jsonCopyTimer !== null) window.clearTimeout(jsonCopyTimer);
});
</script>

<template>
  <CaptureView v-if="captureMode" :mode="captureMode" />

  <div v-else class="page-shell">
    <!-- Top navigation -->
    <header class="topbar">
      <div class="container topbar-inner">
        <a href="#" class="brand">
          <img :src="markUrl" alt="Keytastrophe icon" class="brand-mark" />
          <span class="brand-name">Keytastrophe</span>
        </a>

        <nav class="topnav" aria-label="Primary">
          <a href="#playground" class="nav-link">Playground</a>
          <a href="#themes" class="nav-link">Themes</a>
          <a href="#features" class="nav-link">Craft</a>
          <a href="#install" class="nav-link">Install</a>
          <a
            :href="REPO_URL"
            target="_blank"
            rel="noopener noreferrer"
            class="nav-github"
          >
            <svg viewBox="0 0 20 20" fill="currentColor" aria-hidden="true">
              <path
                fill-rule="evenodd"
                clip-rule="evenodd"
                d="M10 1.667A8.333 8.333 0 0 0 7.367 17.91c.416.075.566-.183.566-.4v-1.425c-2.316.5-2.808-1.116-2.808-1.116-.383-.967-.925-1.225-.925-1.225-.758-.517.058-.508.058-.508.833.058 1.275.858 1.275.858.742 1.275 1.95.908 2.425.692.075-.542.292-.908.533-1.117-1.85-.208-3.8-.925-3.8-4.125 0-.908.325-1.65.858-2.233-.083-.208-.375-1.058.084-2.208 0 0 .7-.225 2.291.85a8.02 8.02 0 0 1 4.167 0c1.592-1.075 2.292-.85 2.292-.85.458 1.15.166 2 .083 2.208.533.583.858 1.325.858 2.233 0 3.208-1.95 3.909-3.808 4.117.3.258.567.767.567 1.542v2.283c0 .225.15.483.575.4A8.333 8.333 0 0 0 10 1.667Z"
              />
            </svg>
            <span>GitHub</span>
          </a>
        </nav>
      </div>
    </header>

    <main>
      <!-- Hero -->
      <section class="hero">
        <div class="container hero-inner">
          <div class="hero-copy">
            <h1 class="hero-title">Every key you press, live on screen.</h1>
            <p class="hero-lead">
              A native, local-only floating keystroke HUD for demos, streams,
              and tutorials.
            </p>

            <div class="hero-actions">
              <a
                :href="RELEASES_URL"
                target="_blank"
                rel="noopener noreferrer"
                class="btn btn--primary"
              >
                <svg viewBox="0 0 20 20" fill="none" aria-hidden="true">
                  <path
                    d="M10 3.5v9m0 0-3.5-3.5M10 12.5l3.5-3.5M4 15.5h12"
                    stroke="currentColor"
                    stroke-width="1.75"
                    stroke-linecap="round"
                    stroke-linejoin="round"
                  />
                </svg>
                <span>Download for macOS (Universal)</span>
              </a>

              <a
                :href="REPO_URL"
                target="_blank"
                rel="noopener noreferrer"
                class="btn btn--secondary"
              >
                <span>View on GitHub</span>
              </a>
            </div>

            <ul class="trust-badges" aria-label="Release details">
              <li class="trust-badge">
                <span class="badge-dot badge-dot--cyan" aria-hidden="true" />
                <span>MIT Open Source</span>
              </li>
              <li class="trust-badge">
                <span class="badge-dot badge-dot--emerald" aria-hidden="true" />
                <span>Zero Telemetry</span>
              </li>
              <li class="trust-badge">
                <span class="badge-dot badge-dot--amber" aria-hidden="true" />
                <span>macOS 12+ (Apple Silicon &amp; Intel)</span>
              </li>
            </ul>
          </div>
        </div>
      </section>

      <!-- Interactive HUD Playground & 20-Theme Switcher -->
      <div class="container playground-container">
        <PlaygroundSection v-model:active-theme-id="activeThemeId" />
      </div>

      <!-- Craft & Privacy Highlights -->
      <section id="features" class="section">
        <div class="container">
          <div class="section-head">
            <h2 class="section-title">Engineered to stay out of your way</h2>
            <p class="section-lead">
              Built like a small macOS utility should be: fast to launch, quiet
              in the menu bar, and strictly local.
            </p>
          </div>

          <div class="highlights-grid">
            <article class="highlight-item">
              <div class="highlight-icon" aria-hidden="true">
                <svg viewBox="0 0 24 24" fill="none">
                  <rect
                    x="4"
                    y="4"
                    width="16"
                    height="16"
                    rx="3.5"
                    stroke="currentColor"
                    stroke-width="1.6"
                  />
                  <path
                    d="M9 12h6M12 9v6"
                    stroke="currentColor"
                    stroke-width="1.6"
                    stroke-linecap="round"
                  />
                </svg>
              </div>
              <h3 class="highlight-title">Native Rust + Tauri 2 + CGEventTap</h3>
              <p class="highlight-body">
                Listens through a dedicated listen-only macOS
                <code>CGEventTap</code> thread with minimal CPU and memory
                overhead. Keystrokes stream strictly over local IPC—zero network
                requests, zero analytics, and nothing written to disk.
              </p>
            </article>

            <article class="highlight-item">
              <div class="highlight-icon" aria-hidden="true">
                <svg viewBox="0 0 24 24" fill="none">
                  <path
                    d="M12 4.5 19 8.5v7L12 19.5 5 15.5v-7L12 4.5Z"
                    stroke="currentColor"
                    stroke-width="1.6"
                    stroke-linejoin="round"
                  />
                  <path
                    d="M12 19.5v-7m0 0 7-4m-7 4-7-4"
                    stroke="currentColor"
                    stroke-width="1.6"
                    stroke-linejoin="round"
                  />
                </svg>
              </div>
              <h3 class="highlight-title">One-File JSON Themes + Live Editor</h3>
              <p class="highlight-body">
                Define 8 core palette colors in a single <code>.json</code> file
                and all 59 HUD, keycap, and Settings tokens derive automatically
                with WCAG-aware contrast. Edit visually in Settings or save into
                the Themes folder for live hot-reload.
              </p>
            </article>

            <article class="highlight-item">
              <div class="highlight-icon" aria-hidden="true">
                <svg viewBox="0 0 24 24" fill="none">
                  <rect
                    x="3.5"
                    y="5.5"
                    width="17"
                    height="13"
                    rx="3"
                    stroke="currentColor"
                    stroke-width="1.6"
                  />
                  <path
                    d="M8.5 13.5h7"
                    stroke="currentColor"
                    stroke-width="1.6"
                    stroke-linecap="round"
                  />
                </svg>
              </div>
              <h3 class="highlight-title">
                Fullscreen HUD, Global Shortcuts &amp; Secure Input Auto-Pause
              </h3>
              <p class="highlight-body">
                Stays visible above fullscreen apps and Spaces with click-through
                lock, global toggle shortcuts, and zero Dock clutter. Pauses
                cleanly when macOS Secure Input activates or whenever you toggle
                Pause Capture before entering sensitive credentials.
              </p>
            </article>
          </div>

          <!-- Live Theme Schema Preview tied to the Playground -->
          <div class="schema-showcase">
            <div class="schema-copy">
              <h3 class="schema-title">
                Currently inspecting: {{ activeTheme.definition.name }}
              </h3>
              <p class="schema-body">
                Switch any theme in the playground above to inspect its minimal
                single-file structure. Drop any valid <code>&lt;id&gt;.json</code>
                into your Themes folder and Keytastrophe reloads it within a
                second—no restart required.
              </p>
              <div class="schema-meta">
                <span>File: <code>{{ activeTheme.definition.id }}.json</code></span>
                <span>59 derived CSS tokens</span>
                <span>64 KB cap &amp; CSS sanitized</span>
              </div>
            </div>

            <div class="code-panel">
              <div class="code-panel-bar">
                <span class="code-filename">
                  {{ activeTheme.definition.id }}.json
                </span>
                <button
                  type="button"
                  class="copy-btn"
                  @click="copyActiveThemeJson"
                >
                  <span class="copy-btn-text" :class="{ 'copy-btn-text--done': copiedThemeJson }">
                    {{ copiedThemeJson ? "Copied JSON" : "Copy JSON" }}
                  </span>
                </button>
              </div>
              <pre class="code-pre"><code>{{ activeThemeSnippet }}</code></pre>
            </div>
          </div>
        </div>
      </section>

      <!-- Quick Install & macOS Setup Guide -->
      <section id="install" class="section section--install">
        <div class="container">
          <div class="section-head">
            <h2 class="section-title">Install on macOS in under a minute</h2>
            <p class="section-lead">
              Universal binary for Apple Silicon and Intel Macs running macOS
              12.0 or newer.
            </p>
          </div>

          <ol class="install-steps">
            <li class="install-step">
              <span class="step-num" aria-hidden="true">1</span>
              <div class="step-body">
                <h3 class="step-title">Download the Universal <code>.dmg</code></h3>
                <p class="step-desc">
                  Grab the latest release from GitHub, open the disk image, and
                  drag <strong>Keytastrophe.app</strong> into your
                  <code>/Applications</code> folder.
                </p>
                <a
                  :href="RELEASES_URL"
                  target="_blank"
                  rel="noopener noreferrer"
                  class="step-link"
                >
                  Open GitHub Releases
                </a>
              </div>
            </li>

            <li class="install-step">
              <span class="step-num" aria-hidden="true">2</span>
              <div class="step-body">
                <h3 class="step-title">
                  Clear Gatekeeper for the unsigned open-source build
                </h3>
                <p class="step-desc">
                  Open-source releases aren’t Apple-notarized yet. Run this once
                  in Terminal to remove the quarantine attribute before opening
                  the app:
                </p>
                <div class="command-bar">
                  <code class="command-text">{{ GATEKEEPER_CMD }}</code>
                  <button
                    type="button"
                    class="copy-btn"
                    :aria-label="
                      copiedCmd
                        ? 'Gatekeeper command copied'
                        : 'Copy Gatekeeper command'
                    "
                    @click="copyGatekeeperCmd"
                  >
                    <span
                      class="copy-btn-text"
                      :class="{ 'copy-btn-text--done': copiedCmd }"
                    >
                      {{ copiedCmd ? "Copied" : "Copy" }}
                    </span>
                  </button>
                </div>
              </div>
            </li>

            <li class="install-step">
              <span class="step-num" aria-hidden="true">3</span>
              <div class="step-body">
                <h3 class="step-title">Grant Input Monitoring permission</h3>
                <p class="step-desc">
                  Launch Keytastrophe and open
                  <strong>Settings → General &amp; Capture → macOS Permissions</strong>.
                  Enable Keytastrophe in
                  <strong>System Settings → Privacy &amp; Security → Input Monitoring</strong>
                  (and <strong>Accessibility</strong> if prompted), then click
                  <strong>Retry</strong> on the HUD or relaunch.
                </p>
              </div>
            </li>
          </ol>
        </div>
      </section>
    </main>

    <!-- Quiet Footer -->
    <footer class="footer">
      <div class="container footer-inner">
        <div class="footer-brand">
          <img :src="markUrl" alt="" class="footer-mark" />
          <div>
            <span class="footer-title">Keytastrophe</span>
            <p class="footer-note">
              Free &amp; open-source under the MIT License. Tested on macOS 12+;
              Windows and Linux X11 backends included as community preview.
            </p>
          </div>
        </div>

        <div class="footer-links">
          <a :href="RELEASES_URL" target="_blank" rel="noopener noreferrer">
            Releases
          </a>
          <a :href="REPO_URL" target="_blank" rel="noopener noreferrer">
            Source Code
          </a>
          <a
            :href="`${REPO_URL}/blob/master/themes/template.theme.json`"
            target="_blank"
            rel="noopener noreferrer"
          >
            Theme Template
          </a>
          <a
            :href="`${REPO_URL}/issues`"
            target="_blank"
            rel="noopener noreferrer"
          >
            Issues
          </a>
        </div>
      </div>
    </footer>
  </div>
</template>

<style scoped>
.page-shell {
  position: relative;
  min-height: 100vh;
  background:
    radial-gradient(ellipse 68% 420px at 14% -40px, rgba(56, 189, 248, 0.085), transparent 68%),
    radial-gradient(ellipse 52% 360px at 88% 20px, rgba(245, 158, 11, 0.055), transparent 66%),
    var(--surface-canvas);
}

.container {
  width: 100%;
  max-width: 1120px;
  margin-inline: auto;
  padding-inline: 24px;
}

/* ── Topbar ─────────────────────────────────────────────────────────────── */

.topbar {
  position: sticky;
  top: 0;
  z-index: 30;
  border-bottom: 1px solid var(--surface-hairline);
  background: rgba(15, 17, 21, 0.82);
  backdrop-filter: blur(14px);
  -webkit-backdrop-filter: blur(14px);
}

.topbar-inner {
  display: flex;
  align-items: center;
  justify-content: space-between;
  height: 60px;
  gap: 16px;
}

.brand {
  display: inline-flex;
  align-items: center;
  gap: 10px;
}

.brand-mark {
  width: 28px;
  height: 28px;
  border-radius: 7px;
  object-fit: cover;
  box-shadow: 0 2px 8px rgba(0, 0, 0, 0.45);
}

.brand-name {
  font-size: 15px;
  font-weight: 650;
  letter-spacing: -0.02em;
  color: var(--ink-primary);
}

.topnav {
  display: flex;
  align-items: center;
  gap: 22px;
}

.nav-link {
  font-size: 13.5px;
  font-weight: 500;
  color: var(--ink-secondary);
  transition: color 140ms ease;
}

.nav-github {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  height: 32px;
  padding: 0 11px;
  border: 1px solid var(--surface-hairline);
  border-radius: 8px;
  background: rgba(255, 255, 255, 0.03);
  font-size: 13px;
  font-weight: 500;
  color: var(--ink-primary);
  transition:
    background-color 140ms ease,
    border-color 140ms ease,
    transform 120ms var(--ease-out);
}

.nav-github svg {
  width: 15px;
  height: 15px;
}

.nav-github:active {
  transform: scale(0.97);
}

@media (hover: hover) and (pointer: fine) {
  .nav-link:hover {
    color: var(--ink-primary);
  }

  .nav-github:hover {
    background: rgba(255, 255, 255, 0.07);
    border-color: var(--surface-hairline-strong);
  }
}

/* ── Hero ───────────────────────────────────────────────────────────────── */

.hero {
  padding: 56px 0 36px;
}

.hero-copy {
  max-width: 840px;
}

.hero-title {
  margin: 0;
  font-size: clamp(34px, 4.8vw, 52px);
  font-weight: 700;
  line-height: 1.08;
  letter-spacing: -0.036em;
  text-wrap: balance;
  color: var(--ink-primary);
}

.hero-lead {
  margin: 16px 0 0;
  max-width: 58ch;
  font-size: clamp(16px, 2vw, 18.5px);
  line-height: 1.55;
  color: var(--ink-secondary);
}

.hero-actions {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 12px;
  margin-top: 26px;
}

.btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 9px;
  height: 44px;
  padding: 0 20px;
  border-radius: 10px;
  font-size: 14.5px;
  font-weight: 600;
  letter-spacing: -0.01em;
  transition:
    background-color 150ms ease,
    border-color 150ms ease,
    transform 130ms var(--ease-out);
}

.btn svg {
  width: 17px;
  height: 17px;
}

.btn:active {
  transform: scale(0.97);
}

.btn--primary {
  background: var(--ink-primary);
  color: #0b0d11;
  box-shadow:
    0 1px 0 rgba(255, 255, 255, 0.3) inset,
    0 8px 24px rgba(0, 0, 0, 0.3);
}

.btn--secondary {
  border: 1px solid var(--surface-hairline-strong);
  background: rgba(255, 255, 255, 0.03);
  color: var(--ink-primary);
}

@media (hover: hover) and (pointer: fine) {
  .btn--primary:hover {
    background: #ffffff;
  }

  .btn--secondary:hover {
    background: rgba(255, 255, 255, 0.08);
    border-color: rgba(255, 255, 255, 0.25);
  }
}

.trust-badges {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 10px 18px;
  margin: 22px 0 0;
  padding: 0;
  list-style: none;
}

.trust-badge {
  display: inline-flex;
  align-items: center;
  gap: 7px;
  font-size: 13px;
  font-weight: 500;
  color: var(--ink-secondary);
}

.badge-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
}

.badge-dot--cyan {
  background: var(--accent-cyan);
}

.badge-dot--emerald {
  background: #34d399;
}

.badge-dot--amber {
  background: var(--accent-amber);
}

.playground-container {
  padding-bottom: 24px;
}

/* ── Sections ───────────────────────────────────────────────────────────── */

.section {
  padding: 72px 0;
}

.section--install {
  border-top: 1px solid var(--surface-hairline);
}

.section-head {
  max-width: 620px;
  margin-bottom: 40px;
}

.section-title {
  margin: 0;
  font-size: clamp(24px, 3vw, 32px);
  font-weight: 650;
  line-height: 1.18;
  letter-spacing: -0.028em;
  color: var(--ink-primary);
}

.section-lead {
  margin: 10px 0 0;
  font-size: 15.5px;
  line-height: 1.6;
  color: var(--ink-secondary);
}

/* Architectural Craft & Privacy Grid */
.highlights-grid {
  display: grid;
  grid-template-columns: repeat(3, minmax(0, 1fr));
  gap: 32px;
  padding-top: 28px;
  border-top: 1px solid var(--surface-hairline);
}

.highlight-item {
  display: flex;
  flex-direction: column;
}

.highlight-icon {
  display: grid;
  place-items: center;
  width: 36px;
  height: 36px;
  margin-bottom: 16px;
  border: 1px solid var(--surface-hairline);
  border-radius: 9px;
  background: rgba(255, 255, 255, 0.03);
  color: var(--accent-cyan);
}

.highlight-icon svg {
  width: 19px;
  height: 19px;
}

.highlight-title {
  margin: 0 0 10px;
  font-size: 16px;
  font-weight: 600;
  letter-spacing: -0.015em;
  color: var(--ink-primary);
}

.highlight-body {
  margin: 0;
  font-size: 14.5px;
  line-height: 1.62;
  color: var(--ink-secondary);
}

.highlight-body code,
.schema-body code,
.schema-meta code,
.step-title code,
.step-desc code {
  padding: 1px 5px;
  border-radius: 5px;
  background: rgba(255, 255, 255, 0.06);
  font-family: var(--font-mono);
  font-size: 0.88em;
  color: var(--ink-primary);
}

/* Live Theme JSON Inspector */
.schema-showcase {
  display: grid;
  grid-template-columns: minmax(0, 1fr) minmax(0, 1.15fr);
  gap: 32px;
  align-items: start;
  margin-top: 52px;
  padding-top: 40px;
  border-top: 1px solid var(--surface-hairline);
}

.schema-title {
  margin: 0 0 10px;
  font-size: 18px;
  font-weight: 600;
  letter-spacing: -0.02em;
  color: var(--ink-primary);
}

.schema-body {
  margin: 0;
  max-width: 50ch;
  font-size: 14.5px;
  line-height: 1.65;
  color: var(--ink-secondary);
}

.schema-meta {
  display: flex;
  flex-wrap: wrap;
  gap: 8px 16px;
  margin-top: 18px;
  font-size: 12.5px;
  color: var(--ink-tertiary);
}

.code-panel {
  border: 1px solid var(--surface-hairline);
  border-radius: 12px;
  background: var(--surface-recessed);
  overflow: hidden;
}

.code-panel-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  padding: 9px 14px;
  border-bottom: 1px solid var(--surface-hairline);
  background: rgba(255, 255, 255, 0.02);
}

.code-filename {
  font-family: var(--font-mono);
  font-size: 12px;
  color: var(--ink-secondary);
}

.code-pre {
  margin: 0;
  padding: 14px 16px;
  overflow-x: auto;
  font-family: var(--font-mono);
  font-size: 12.5px;
  line-height: 1.55;
  color: #cdd6f4;
}

/* ── Sequential Install Guide ───────────────────────────────────────────── */

.install-steps {
  display: flex;
  flex-direction: column;
  gap: 0;
  margin: 0;
  padding: 0;
  list-style: none;
  border-top: 1px solid var(--surface-hairline);
}

.install-step {
  display: grid;
  grid-template-columns: 44px minmax(0, 1fr);
  gap: 18px;
  padding: 26px 0;
  border-bottom: 1px solid var(--surface-hairline);
}

.step-num {
  display: grid;
  place-items: center;
  width: 32px;
  height: 32px;
  border: 1px solid var(--surface-hairline-strong);
  border-radius: 8px;
  background: rgba(255, 255, 255, 0.03);
  font-size: 13.5px;
  font-weight: 600;
  font-variant-numeric: tabular-nums;
  color: var(--ink-primary);
}

.step-title {
  margin: 2px 0 8px;
  font-size: 16.5px;
  font-weight: 600;
  letter-spacing: -0.015em;
  color: var(--ink-primary);
}

.step-desc {
  margin: 0;
  max-width: 66ch;
  font-size: 14.5px;
  line-height: 1.62;
  color: var(--ink-secondary);
}

.step-desc strong {
  font-weight: 600;
  color: var(--ink-primary);
}

.step-link {
  display: inline-flex;
  align-items: center;
  margin-top: 12px;
  font-size: 14px;
  font-weight: 550;
  color: var(--accent-cyan);
  text-decoration: underline;
  text-underline-offset: 4px;
  text-decoration-color: rgba(56, 189, 248, 0.45);
  transition: text-decoration-color 140ms ease;
}

@media (hover: hover) and (pointer: fine) {
  .step-link:hover {
    text-decoration-color: var(--accent-cyan);
  }
}

.command-bar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  max-width: 560px;
  margin-top: 14px;
  padding: 10px 12px 10px 14px;
  border: 1px solid var(--surface-hairline-strong);
  border-radius: 10px;
  background: var(--surface-recessed);
}

.command-text {
  overflow-x: auto;
  white-space: nowrap;
  font-family: var(--font-mono);
  font-size: 13px;
  color: #e2e8f0;
}

.copy-btn {
  display: inline-flex;
  flex: none;
  align-items: center;
  justify-content: center;
  height: 28px;
  padding: 0 11px;
  border: 1px solid var(--surface-hairline-strong);
  border-radius: 7px;
  background: rgba(255, 255, 255, 0.06);
  color: var(--ink-primary);
  font-size: 12px;
  font-weight: 550;
  transition:
    background-color 140ms ease,
    border-color 140ms ease,
    transform 120ms var(--ease-out);
}

.copy-btn:active {
  transform: scale(0.97);
}

@media (hover: hover) and (pointer: fine) {
  .copy-btn:hover {
    background: rgba(255, 255, 255, 0.12);
  }
}

.copy-btn-text {
  transition: color 140ms ease;
}

.copy-btn-text--done {
  color: #34d399;
}

/* ── Footer ─────────────────────────────────────────────────────────────── */

.footer {
  border-top: 1px solid var(--surface-hairline);
  padding: 34px 0 44px;
}

.footer-inner {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 20px;
}

.footer-brand {
  display: flex;
  align-items: center;
  gap: 12px;
}

.footer-mark {
  width: 28px;
  height: 28px;
  border-radius: 7px;
  object-fit: cover;
}

.footer-title {
  display: block;
  font-size: 14px;
  font-weight: 600;
  color: var(--ink-primary);
}

.footer-note {
  margin: 2px 0 0;
  font-size: 12.5px;
  color: var(--ink-tertiary);
}

.footer-links {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 18px;
  font-size: 13px;
  color: var(--ink-secondary);
}

@media (hover: hover) and (pointer: fine) {
  .footer-links a:hover {
    color: var(--ink-primary);
  }
}

@media (max-width: 900px) {
  .highlights-grid {
    grid-template-columns: 1fr;
    gap: 28px;
  }

  .schema-showcase {
    grid-template-columns: 1fr;
  }
}

@media (max-width: 640px) {
  .container {
    padding-inline: 16px;
  }

  .nav-link {
    display: none;
  }

  .hero {
    padding: 36px 0 26px;
  }

  .section {
    padding: 52px 0;
  }

  .install-step {
    grid-template-columns: 34px minmax(0, 1fr);
    gap: 12px;
  }
}
</style>
