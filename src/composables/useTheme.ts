import {
  computed,
  onBeforeUnmount,
  onMounted,
  ref,
  watch,
  type ComputedRef,
  type Ref,
} from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { applyThemeToDocument } from "../themes/applyTheme";
import {
  BUILTIN_THEMES,
  findThemeById,
  getDefaultTheme,
  mergeThemeCatalog,
} from "../themes/registry";
import {
  MAX_CUSTOM_THEME_BYTES,
  THEME_ID_PATTERN,
  resolveTheme,
  validateTheme,
  type ResolvedTheme,
  type ThemeAppearance,
  type ThemeDefinition,
  type ThemeEntry,
} from "../themes/schema";
import {
  DEFAULT_SETTINGS,
  useSettings,
  type Settings,
} from "./useSettings";

export interface CustomThemeFile {
  id: string;
  fileName: string;
  filePath: string;
  rawJson: string;
}

export interface CustomThemeDiagnostic {
  fileName: string;
  filePath: string;
  error: string;
}

export interface CustomThemesSnapshot {
  themesDir: string;
  themes: CustomThemeFile[];
  errors: CustomThemeDiagnostic[];
}

export type ThemeMutationResult =
  | { ok: true; entry: ThemeEntry }
  | { ok: false; errors: string[] };

export interface UseThemeOptions {
  /** Optional external settings ref; defaults to the shared `useSettings()`. */
  settings?: Ref<Settings | null>;
  /**
   * Sync native HUD surface effects via `set_hud_surface_mode`.
   * Defaults to `true` in the HUD window and `false` in Settings.
   */
  syncNativeSurface?: boolean;
}

export interface UseThemeReturn {
  allThemes: ComputedRef<ThemeEntry[]>;
  builtinThemes: ComputedRef<readonly ThemeEntry[]>;
  customThemes: Ref<ThemeEntry[]>;
  customThemeErrors: Ref<CustomThemeDiagnostic[]>;
  themesDir: Ref<string | null>;
  activeTheme: ComputedRef<ThemeEntry>;
  resolvedActiveTheme: ComputedRef<ResolvedTheme>;
  systemAppearance: Ref<ThemeAppearance>;
  refreshCustomThemes: () => Promise<void>;
  saveCustomTheme: (
    themeOrJson: ThemeDefinition | string,
  ) => Promise<ThemeMutationResult>;
  deleteCustomTheme: (id: string) => Promise<void>;
  openThemesFolder: () => Promise<string>;
  importThemeJson: (
    rawJson: string,
    fallbackFileName?: string,
  ) => Promise<ThemeMutationResult>;
  exportThemeJson: (themeOrId: ThemeDefinition | string) => string;
}

export const themeCommands = {
  listCustomThemes: () => invoke<CustomThemesSnapshot>("list_custom_themes"),
  saveCustomTheme: (id: string, rawJson: string) =>
    invoke<CustomThemeFile>("save_custom_theme", { id, rawJson }),
  deleteCustomTheme: (id: string) =>
    invoke<void>("delete_custom_theme", { id }),
  openThemesFolder: () => invoke<string>("open_themes_folder"),
};

function detectSystemAppearance(): ThemeAppearance {
  if (
    typeof window !== "undefined" &&
    typeof window.matchMedia === "function"
  ) {
    return window.matchMedia("(prefers-color-scheme: dark)").matches
      ? "dark"
      : "light";
  }
  return "dark";
}

function byteLength(text: string): number {
  return new TextEncoder().encode(text).byteLength;
}

export function slugifyFileName(fileName: string): string {
  const stem = fileName
    .split(/[\\/]/)
    .pop()
    ?.replace(/\.json$/i, "")
    .toLowerCase()
    .replace(/[^a-z0-9-]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 48);
  return stem && THEME_ID_PATTERN.test(stem) ? stem : "";
}

export function parseSnapshot(snapshot: CustomThemesSnapshot): {
  entries: ThemeEntry[];
  diagnostics: CustomThemeDiagnostic[];
} {
  const entries: ThemeEntry[] = [];
  const diagnostics: CustomThemeDiagnostic[] = [...snapshot.errors];

  for (const file of snapshot.themes) {
    if (byteLength(file.rawJson) > MAX_CUSTOM_THEME_BYTES) {
      diagnostics.push({
        fileName: file.fileName,
        filePath: file.filePath,
        error: `Theme exceeds maximum size of ${MAX_CUSTOM_THEME_BYTES / 1024} KB`,
      });
      continue;
    }

    let parsed: unknown;
    try {
      parsed = JSON.parse(file.rawJson);
    } catch (cause) {
      diagnostics.push({
        fileName: file.fileName,
        filePath: file.filePath,
        error: `Invalid JSON: ${cause instanceof Error ? cause.message : String(cause)}`,
      });
      continue;
    }

    const validation = validateTheme(parsed);
    if (!validation.ok) {
      diagnostics.push({
        fileName: file.fileName,
        filePath: file.filePath,
        error: validation.errors.join("; "),
      });
      continue;
    }

    entries.push({
      definition: validation.theme,
      resolved: resolveTheme(validation.theme),
      source: "custom",
      fileName: file.fileName,
      filePath: file.filePath,
    });
  }

  return { entries, diagnostics };
}

export function resolveActiveThemeEntry(
  settings: Pick<
    Settings,
    "syncThemeWithSystem" | "lightThemeId" | "darkThemeId" | "themeId"
  >,
  appearance: ThemeAppearance,
  catalog: readonly ThemeEntry[],
): ThemeEntry {
  const desiredId = settings.syncThemeWithSystem
    ? appearance === "light"
      ? settings.lightThemeId
      : settings.darkThemeId
    : settings.themeId;

  return findThemeById(desiredId, catalog) ?? getDefaultTheme(appearance);
}

/**
 * Prepares raw imported JSON text for validation/saving, inferring `id` from
 * `fallbackFileName` and defaulting `schemaVersion` to `1` when omitted.
 */
export function prepareImportedThemePayload(
  rawJson: string,
  fallbackFileName?: string,
): { ok: true; payload: ThemeDefinition } | { ok: false; errors: string[] } {
  if (byteLength(rawJson) > MAX_CUSTOM_THEME_BYTES) {
    return {
      ok: false,
      errors: [`Theme file exceeds ${MAX_CUSTOM_THEME_BYTES / 1024} KB limit`],
    };
  }

  let parsed: unknown;
  try {
    parsed = JSON.parse(rawJson);
  } catch (cause) {
    return {
      ok: false,
      errors: [
        `Invalid JSON: ${cause instanceof Error ? cause.message : String(cause)}`,
      ],
    };
  }

  if (
    typeof parsed === "object" &&
    parsed !== null &&
    !Array.isArray(parsed) &&
    fallbackFileName
  ) {
    const record = parsed as Record<string, unknown>;
    if (record.id === undefined) {
      const inferred = slugifyFileName(fallbackFileName);
      if (inferred) {
        record.id = inferred;
      }
    }
    if (record.schemaVersion === undefined) {
      record.schemaVersion = 1;
    }
  }

  const validation = validateTheme(parsed);
  if (!validation.ok) {
    return { ok: false, errors: validation.errors };
  }

  return { ok: true, payload: validation.theme };
}

/**
 * Reactive theme controller combining built-in and custom single-file themes,
 * watching OS light/dark changes and `"themes-changed"`, and applying active
 * `--st-*` CSS tokens to `document.documentElement`.
 */
export function useTheme(options: UseThemeOptions = {}): UseThemeReturn {
  const settings = options.settings ?? useSettings();
  const syncNativeSurface =
    options.syncNativeSurface ??
    (typeof document !== "undefined" &&
      document.documentElement.dataset.window === "hud");

  const systemAppearance = ref<ThemeAppearance>(detectSystemAppearance());
  const customThemes = ref<ThemeEntry[]>([]);
  const customThemeErrors = ref<CustomThemeDiagnostic[]>([]);
  const themesDir = ref<string | null>(null);

  const builtinThemes = computed<readonly ThemeEntry[]>(() => BUILTIN_THEMES);

  const allThemes = computed<ThemeEntry[]>(() =>
    mergeThemeCatalog(builtinThemes.value, customThemes.value),
  );

  const activeTheme = computed<ThemeEntry>(() =>
    resolveActiveThemeEntry(
      settings.value ?? DEFAULT_SETTINGS,
      systemAppearance.value,
      allThemes.value,
    ),
  );

  const resolvedActiveTheme = computed<ResolvedTheme>(
    () => activeTheme.value.resolved,
  );

  watch(
    resolvedActiveTheme,
    (resolved) => {
      applyThemeToDocument(resolved, { syncNativeSurface });
    },
    { immediate: true },
  );

  async function refreshCustomThemes(): Promise<void> {
    try {
      const snapshot = await themeCommands.listCustomThemes();
      themesDir.value = snapshot.themesDir;
      const { entries, diagnostics } = parseSnapshot(snapshot);
      customThemes.value = entries;
      customThemeErrors.value = diagnostics;
    } catch (cause) {
      // Safe fallback when running outside Tauri (e.g. browser preview/tests).
      console.error("Could not load custom themes:", cause);
    }
  }

  async function saveCustomTheme(
    themeOrJson: ThemeDefinition | string,
  ): Promise<ThemeMutationResult> {
    let rawInput: unknown = themeOrJson;
    if (typeof themeOrJson === "string") {
      if (byteLength(themeOrJson) > MAX_CUSTOM_THEME_BYTES) {
        return {
          ok: false,
          errors: [
            `Theme file exceeds ${MAX_CUSTOM_THEME_BYTES / 1024} KB limit`,
          ],
        };
      }
      try {
        rawInput = JSON.parse(themeOrJson);
      } catch (cause) {
        return {
          ok: false,
          errors: [
            `Invalid JSON: ${cause instanceof Error ? cause.message : String(cause)}`,
          ],
        };
      }
    }

    const validation = validateTheme(rawInput);
    if (!validation.ok) {
      return { ok: false, errors: validation.errors };
    }

    const formatted = `${JSON.stringify(validation.theme, null, 2)}\n`;
    if (byteLength(formatted) > MAX_CUSTOM_THEME_BYTES) {
      return {
        ok: false,
        errors: [
          `Serialized theme exceeds ${MAX_CUSTOM_THEME_BYTES / 1024} KB limit`,
        ],
      };
    }

    try {
      const saved = await themeCommands.saveCustomTheme(
        validation.theme.id,
        formatted,
      );
      const entry: ThemeEntry = {
        definition: validation.theme,
        resolved: resolveTheme(validation.theme),
        source: "custom",
        fileName: saved.fileName,
        filePath: saved.filePath,
      };
      await refreshCustomThemes();
      return { ok: true, entry };
    } catch (cause) {
      return {
        ok: false,
        errors: [
          `Could not save custom theme: ${cause instanceof Error ? cause.message : String(cause)}`,
        ],
      };
    }
  }

  async function importThemeJson(
    rawJson: string,
    fallbackFileName?: string,
  ): Promise<ThemeMutationResult> {
    const prepared = prepareImportedThemePayload(rawJson, fallbackFileName);
    if (!prepared.ok) {
      return prepared;
    }

    return saveCustomTheme(prepared.payload);
  }

  async function deleteCustomTheme(id: string): Promise<void> {
    await themeCommands.deleteCustomTheme(id);
    await refreshCustomThemes();
  }

  async function openThemesFolder(): Promise<string> {
    const dir = await themeCommands.openThemesFolder();
    themesDir.value = dir;
    return dir;
  }

  function exportThemeJson(themeOrId: ThemeDefinition | string): string {
    const definition =
      typeof themeOrId === "string"
        ? (findThemeById(themeOrId, allThemes.value)?.definition ??
          activeTheme.value.definition)
        : themeOrId;

    return `${JSON.stringify(definition, null, 2)}\n`;
  }

  let unlistenThemes: UnlistenFn | undefined;
  let mediaQuery: MediaQueryList | null = null;
  let disposed = false;

  const onSystemThemeChange = (event: MediaQueryListEvent) => {
    systemAppearance.value = event.matches ? "dark" : "light";
  };

  onMounted(async () => {
    if (
      typeof window !== "undefined" &&
      typeof window.matchMedia === "function"
    ) {
      mediaQuery = window.matchMedia("(prefers-color-scheme: dark)");
      systemAppearance.value = mediaQuery.matches ? "dark" : "light";
      mediaQuery.addEventListener("change", onSystemThemeChange);
    }

    try {
      const stop = await listen("themes-changed", () => {
        void refreshCustomThemes();
      });
      if (disposed) {
        stop();
        return;
      }
      unlistenThemes = stop;
    } catch (cause) {
      console.error("Could not subscribe to themes-changed:", cause);
    }

    await refreshCustomThemes();
  });

  onBeforeUnmount(() => {
    disposed = true;
    unlistenThemes?.();
    mediaQuery?.removeEventListener("change", onSystemThemeChange);
  });

  return {
    allThemes,
    builtinThemes,
    customThemes,
    customThemeErrors,
    themesDir,
    activeTheme,
    resolvedActiveTheme,
    systemAppearance,
    refreshCustomThemes,
    saveCustomTheme,
    deleteCustomTheme,
    openThemesFolder,
    importThemeJson,
    exportThemeJson,
  };
}
