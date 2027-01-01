import { themeToCssVars } from "../../src/themes/applyTheme";
import {
  resolveTheme,
  validateTheme,
  type HudSurfaceMode,
  type ResolvedTheme,
  type ThemeAppearance,
  type ThemeDefinition,
  type ThemeEntry,
} from "../../src/themes/schema";

export { themeToCssVars };
export type { HudSurfaceMode, ResolvedTheme, ThemeAppearance, ThemeDefinition, ThemeEntry };

export const DEFAULT_THEME_ID = "glass-dark";

const FEATURED_ORDER: Readonly<Record<string, number>> = {
  "glass-dark": 0,
  "glass-light": 1,
  "catppuccin-mocha": 2,
  "tokyo-night": 3,
  dracula: 4,
};

const rawBuiltinModules = import.meta.glob("../../src/themes/builtin/*.json", {
  eager: true,
  import: "default",
}) as Record<string, unknown>;

function buildShowcaseThemes(): readonly ThemeEntry[] {
  const entries: ThemeEntry[] = [];
  const seen = new Set<string>();

  for (const [modulePath, raw] of Object.entries(rawBuiltinModules)) {
    const fileName = modulePath.split(/[\\/]/).pop() ?? modulePath;
    const validation = validateTheme(raw);
    if (!validation.ok) {
      console.error(`Skipped invalid theme "${fileName}":`, validation.errors);
      continue;
    }
    if (seen.has(validation.theme.id)) {
      continue;
    }
    seen.add(validation.theme.id);
    entries.push({
      definition: validation.theme,
      resolved: resolveTheme(validation.theme),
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

/** All 20 validated & resolved themes imported directly from `src/themes/builtin/*.json`. */
export const SHOWCASE_THEMES: readonly ThemeEntry[] = buildShowcaseThemes();

const THEMES_BY_ID = new Map<string, ThemeEntry>(
  SHOWCASE_THEMES.map((entry) => [entry.definition.id, entry]),
);

export function findShowcaseTheme(id: string): ThemeEntry {
  return (
    THEMES_BY_ID.get(id) ??
    THEMES_BY_ID.get(DEFAULT_THEME_ID) ??
    SHOWCASE_THEMES[0]
  );
}

export function surfaceModeLabel(mode: HudSurfaceMode): string {
  switch (mode) {
    case "native-glass":
      return "Liquid Glass";
    case "translucent":
      return "Translucent";
    case "solid":
      return "Solid";
  }
}

/** Compact single-file JSON preview for the active theme's schema snippet. */
export function formatCompactThemeSnippet(def: ThemeDefinition): string {
  const minimal = {
    $schema:
      "https://raw.githubusercontent.com/livghit/Keytastrophe/master/src/themes/theme.schema.json",
    schemaVersion: def.schemaVersion,
    id: def.id,
    name: def.name,
    appearance: def.appearance,
    palette: def.palette,
    hud: {
      surfaceMode: def.hud?.surfaceMode ?? "translucent",
    },
  };
  return JSON.stringify(minimal, null, 2);
}
