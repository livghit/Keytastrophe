import { describe, it } from "node:test";
import assert from "node:assert/strict";
import {
  parseSnapshot,
  prepareImportedThemePayload,
  resolveActiveThemeEntry,
  slugifyFileName,
} from "./useTheme";
import {
  DEFAULT_DARK_THEME_ID,
  DEFAULT_LIGHT_THEME_ID,
  getDefaultTheme,
} from "../themes/registry";
import {
  MAX_CUSTOM_THEME_BYTES,
  createMinimalThemeTemplate,
  resolveTheme,
  type ThemeEntry,
} from "../themes/schema";

describe("slugifyFileName & prepareImportedThemePayload", () => {
  it("normalizes filenames into valid kebab-case slugs", () => {
    assert.equal(slugifyFileName("My Cool Theme.json"), "my-cool-theme");
    assert.equal(slugifyFileName("path/to/Midnight_Glow.JSON"), "midnight-glow");
    assert.equal(slugifyFileName("---.json"), "");
  });

  it("infers missing id and schemaVersion when importing minimal theme JSON", () => {
    const raw = JSON.stringify({
      name: "Ocean Mist",
      appearance: "dark",
      palette: {
        bg: "#101820",
        surface: "#1a2634",
        fg: "#eaf2f8",
        fgMuted: "#95a5a6",
        accent: "#38bdf8",
        accentSecondary: "#a78bfa",
        border: "rgba(255,255,255,0.14)",
        danger: "#f87171",
      },
    });

    const prepared = prepareImportedThemePayload(raw, "Ocean Mist.json");
    assert.equal(prepared.ok, true);
    if (prepared.ok) {
      assert.equal(prepared.payload.id, "ocean-mist");
      assert.equal(prepared.payload.schemaVersion, 1);
      assert.equal(prepared.payload.name, "Ocean Mist");
    }
  });

  it("rejects oversized or malformed imported JSON cleanly", () => {
    const invalidJson = prepareImportedThemePayload("{not valid", "bad.json");
    assert.equal(invalidJson.ok, false);

    const huge = "x".repeat(MAX_CUSTOM_THEME_BYTES + 10);
    const oversized = prepareImportedThemePayload(huge, "huge.json");
    assert.equal(oversized.ok, false);
  });
});

describe("parseSnapshot & active theme fallback resolution", () => {
  it("separates valid custom theme files from invalid diagnostics", () => {
    const validTheme = createMinimalThemeTemplate({
      id: "amber-dusk",
      name: "Amber Dusk",
    });

    const { entries, diagnostics } = parseSnapshot({
      themesDir: "/tmp/themes",
      themes: [
        {
          id: "amber-dusk",
          fileName: "amber-dusk.json",
          filePath: "/tmp/themes/amber-dusk.json",
          rawJson: JSON.stringify(validTheme),
        },
        {
          id: "broken",
          fileName: "broken.json",
          filePath: "/tmp/themes/broken.json",
          rawJson: "{ bad json",
        },
      ],
      errors: [
        {
          fileName: "bad_name.json",
          filePath: "/tmp/themes/bad_name.json",
          error: "Invalid filename stem",
        },
      ],
    });

    assert.equal(entries.length, 1);
    assert.equal(entries[0].definition.id, "amber-dusk");
    assert.equal(entries[0].source, "custom");
    assert.equal(diagnostics.length, 2);
  });

  it("falls back to default light/dark theme when an active custom theme is deleted externally", () => {
    const customDef = createMinimalThemeTemplate({
      id: "deleted-soon",
      name: "Deleted Soon",
      appearance: "dark",
    });
    const customEntry: ThemeEntry = {
      definition: customDef,
      resolved: resolveTheme(customDef),
      source: "custom",
    };

    const settings = {
      syncThemeWithSystem: false,
      themeId: "deleted-soon",
      lightThemeId: DEFAULT_LIGHT_THEME_ID,
      darkThemeId: "deleted-soon",
    };

    // Present in catalog -> resolves custom theme
    const present = resolveActiveThemeEntry(settings, "dark", [customEntry]);
    assert.equal(present.definition.id, "deleted-soon");

    // Deleted externally (removed from catalog) -> falls back safely to default dark/light
    const fallbackDark = resolveActiveThemeEntry(settings, "dark", []);
    assert.equal(fallbackDark.definition.id, getDefaultTheme("dark").definition.id);
    assert.equal(fallbackDark.definition.id, DEFAULT_DARK_THEME_ID);

    const fallbackLight = resolveActiveThemeEntry(
      { ...settings, syncThemeWithSystem: true, lightThemeId: "missing-light" },
      "light",
      [],
    );
    assert.equal(fallbackLight.definition.id, DEFAULT_LIGHT_THEME_ID);
  });
});
