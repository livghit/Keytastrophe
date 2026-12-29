import {
  createMinimalThemeTemplate,
  resolveTheme,
  validateTheme,
  type ThemeAppearance,
  type ThemeEntry,
} from "./schema";

export const DEFAULT_DARK_THEME_ID = "glass-dark";
export const DEFAULT_LIGHT_THEME_ID = "glass-light";

const FEATURED_ORDER: Record<string, number> = {
  [DEFAULT_DARK_THEME_ID]: 0,
  [DEFAULT_LIGHT_THEME_ID]: 1,
};

function fileStemFromPath(modulePath: string): string {
  const fileName = modulePath.split(/[\\/]/).pop() ?? modulePath;
  return fileName.replace(/\.json$/i, "");
}

function loadViteBuiltinModules(): Record<string, unknown> {
  try {
    return import.meta.glob("./builtin/*.json", {
      eager: true,
      import: "default",
    });
  } catch {
    // Non-Vite runtimes (such as direct `bun test`) fall back cleanly;
    // tests can build catalogs directly via `buildBuiltinRegistry()`.
    return {};
  }
}

/**
 * Validates, resolves, and sorts a map of `{ [filePath]: rawJsonObject }` into
 * built-in `ThemeEntry` records. Liquid Glass defaults sort first, followed by
 * all other themes in alphabetical order by display name.
 */
export function buildBuiltinRegistry(
  rawModules: Record<string, unknown>,
): ThemeEntry[] {
  const entries: ThemeEntry[] = [];
  const seenIds = new Set<string>();

  for (const [modulePath, raw] of Object.entries(rawModules)) {
    const fileName = modulePath.split(/[\\/]/).pop() ?? modulePath;
    const expectedId = fileStemFromPath(modulePath);
    const result = validateTheme(raw);

    if (!result.ok) {
      const details = result.errors.join("; ");
      console.error(`Invalid built-in theme "${fileName}": ${details}`);
      continue;
    }

    if (result.theme.id !== expectedId) {
      console.error(
        `Built-in theme "${fileName}" id "${result.theme.id}" does not match filename stem "${expectedId}"`,
      );
      continue;
    }

    if (seenIds.has(result.theme.id)) {
      console.error(`Duplicate built-in theme id "${result.theme.id}"`);
      continue;
    }

    seenIds.add(result.theme.id);
    entries.push({
      definition: result.theme,
      resolved: resolveTheme(result.theme),
      source: "builtin",
      fileName,
    });
  }

  entries.sort((a, b) => {
    const rankA = FEATURED_ORDER[a.definition.id] ?? 100;
    const rankB = FEATURED_ORDER[b.definition.id] ?? 100;
    if (rankA !== rankB) {
      return rankA - rankB;
    }
    return a.definition.name.localeCompare(b.definition.name);
  });

  return entries;
}

const FALLBACK_DARK_ENTRY: ThemeEntry = (() => {
  const def = createMinimalThemeTemplate({
    id: DEFAULT_DARK_THEME_ID,
    name: "Liquid Glass Dark",
    appearance: "dark",
    family: "Liquid Glass",
    pairId: DEFAULT_LIGHT_THEME_ID,
    hud: { surfaceMode: "native-glass" },
  });
  return {
    definition: def,
    resolved: resolveTheme(def),
    source: "builtin",
  };
})();

const FALLBACK_LIGHT_ENTRY: ThemeEntry = (() => {
  const def = createMinimalThemeTemplate({
    id: DEFAULT_LIGHT_THEME_ID,
    name: "Liquid Glass Light",
    appearance: "light",
    family: "Liquid Glass",
    pairId: DEFAULT_DARK_THEME_ID,
    hud: { surfaceMode: "native-glass" },
  });
  return {
    definition: def,
    resolved: resolveTheme(def),
    source: "builtin",
  };
})();

/** All auto-discovered built-in single-file themes from `src/themes/builtin/*.json`. */
export const BUILTIN_THEMES: readonly ThemeEntry[] = buildBuiltinRegistry(
  loadViteBuiltinModules(),
);

const BUILTIN_BY_ID = new Map<string, ThemeEntry>(
  BUILTIN_THEMES.map((entry) => [entry.definition.id, entry]),
);

export function isBuiltinThemeId(
  id: string,
  builtin?: readonly ThemeEntry[],
): boolean {
  if (builtin !== undefined) {
    return builtin.some((entry) => entry.definition.id === id);
  }
  return (
    BUILTIN_BY_ID.has(id) ||
    id === DEFAULT_DARK_THEME_ID ||
    id === DEFAULT_LIGHT_THEME_ID
  );
}

export function getDefaultThemeId(appearance: ThemeAppearance): string {
  return appearance === "light"
    ? DEFAULT_LIGHT_THEME_ID
    : DEFAULT_DARK_THEME_ID;
}

export function getDefaultTheme(appearance: ThemeAppearance): ThemeEntry {
  const id = getDefaultThemeId(appearance);
  return (
    BUILTIN_BY_ID.get(id) ??
    (appearance === "light" ? FALLBACK_LIGHT_ENTRY : FALLBACK_DARK_ENTRY)
  );
}

/**
 * Merges built-in and custom themes into one deduplicated catalog.
 * Custom themes with the same ID override built-ins; new custom themes sort
 * alphabetically after built-ins.
 */
export function mergeThemeCatalog(
  builtin: readonly ThemeEntry[],
  custom: readonly ThemeEntry[],
): ThemeEntry[] {
  const customById = new Map(custom.map((entry) => [entry.definition.id, entry]));
  const merged: ThemeEntry[] = [];
  const usedIds = new Set<string>();

  for (const entry of builtin) {
    const override = customById.get(entry.definition.id);
    merged.push(override ?? entry);
    usedIds.add(entry.definition.id);
  }

  const extraCustom = custom
    .filter((entry) => !usedIds.has(entry.definition.id))
    .sort((a, b) => a.definition.name.localeCompare(b.definition.name));

  return [...merged, ...extraCustom];
}

export function findThemeById(
  id: string,
  catalog: readonly ThemeEntry[] = BUILTIN_THEMES,
): ThemeEntry | undefined {
  return catalog.find((entry) => entry.definition.id === id);
}
