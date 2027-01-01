import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";
import {
  MAX_CUSTOM_THEME_BYTES,
  createMinimalThemeTemplate,
  isSafeCssValue,
  resolveTheme,
  validateTheme,
  type ThemeDefinition,
} from "./schema";
import {
  DEFAULT_DARK_THEME_ID,
  DEFAULT_LIGHT_THEME_ID,
  buildBuiltinRegistry,
  findThemeById,
  getDefaultTheme,
  isBuiltinThemeId,
  mergeThemeCatalog,
} from "./registry";
import {
  REQUIRED_CSS_VAR_NAMES,
  applyThemeToDocument,
  parsePixelRadius,
  themeToCssVars,
} from "./applyTheme";

const THEMES_DIR = dirname(fileURLToPath(import.meta.url));
const BUILTIN_DIR = join(THEMES_DIR, "builtin");

const EXPECTED_BUILTIN_IDS = [
  "glass-dark",
  "glass-light",
  "catppuccin-mocha",
  "catppuccin-latte",
  "tokyo-night",
  "tokyo-night-day",
  "dracula",
  "nord",
  "gruvbox-dark",
  "gruvbox-light",
  "one-dark",
  "solarized-dark",
  "solarized-light",
  "rose-pine",
  "rose-pine-dawn",
  "kanagawa",
  "monokai",
  "github-dark",
  "github-light",
  "everforest-dark",
] as const;

function loadBuiltinFilesFromDisk(): Record<string, unknown> {
  const files = readdirSync(BUILTIN_DIR)
    .filter((file) => file.endsWith(".json"))
    .sort();
  const modules: Record<string, unknown> = {};
  for (const file of files) {
    const rawText = readFileSync(join(BUILTIN_DIR, file), "utf8");
    assert.ok(
      Buffer.byteLength(rawText, "utf8") <= MAX_CUSTOM_THEME_BYTES,
      `${file} exceeds ${MAX_CUSTOM_THEME_BYTES} bytes`,
    );
    modules[`./builtin/${file}`] = JSON.parse(rawText);
  }
  return modules;
}

describe("built-in single-file themes", () => {
  const rawModules = loadBuiltinFilesFromDisk();
  const catalog = buildBuiltinRegistry(rawModules);
  const byId = new Map(catalog.map((entry) => [entry.definition.id, entry]));

  it("includes all expected built-in themes and validates every discovered JSON file", () => {
    assert.ok(
      Object.keys(rawModules).length >= EXPECTED_BUILTIN_IDS.length,
      `Expected at least ${EXPECTED_BUILTIN_IDS.length} built-in theme files`,
    );
    assert.equal(catalog.length, Object.keys(rawModules).length);

    for (const expectedId of EXPECTED_BUILTIN_IDS) {
      assert.ok(
        byId.has(expectedId),
        `Missing expected built-in theme "${expectedId}"`,
      );
    }

    for (const [modulePath, raw] of Object.entries(rawModules)) {
      const result = validateTheme(raw);
      assert.equal(
        result.ok,
        true,
        `${modulePath} failed validation: ${result.ok ? "" : result.errors.join("; ")}`,
      );
      if (result.ok) {
        const stem = modulePath.replace(/^\.\/builtin\//, "").replace(/\.json$/, "");
        assert.equal(result.theme.id, stem);
        assert.ok(byId.has(stem), `Discovered built-in theme "${stem}" was not registered`);
      }
    }
  });

  it("orders Liquid Glass defaults first and remaining themes alphabetically", () => {
    assert.equal(catalog[0]?.definition.id, DEFAULT_DARK_THEME_ID);
    assert.equal(catalog[1]?.definition.id, DEFAULT_LIGHT_THEME_ID);

    const restNames = catalog.slice(2).map((entry) => entry.definition.name);
    const sortedNames = [...restNames].sort((a, b) => a.localeCompare(b));
    assert.deepEqual(restNames, sortedNames);
  });

  it("uses native-glass for Liquid Glass themes and painted surfaces for color schemes", () => {
    assert.equal(byId.get("glass-dark")?.resolved.hud.surfaceMode, "native-glass");
    assert.equal(byId.get("glass-light")?.resolved.hud.surfaceMode, "native-glass");

    for (const entry of catalog) {
      if (entry.definition.id === "glass-dark" || entry.definition.id === "glass-light") {
        continue;
      }
      assert.ok(
        entry.resolved.hud.surfaceMode === "translucent" ||
          entry.resolved.hud.surfaceMode === "solid",
        `${entry.definition.id} should use translucent or solid surfaceMode`,
      );
    }
  });

  it("enforces reciprocal pairId links with opposite appearances", () => {
    let pairCount = 0;
    for (const entry of catalog) {
      const { id, pairId, appearance } = entry.definition;
      if (!pairId) continue;

      pairCount += 1;
      const counterpart = byId.get(pairId);
      assert.ok(
        counterpart,
        `${id} declares pairId "${pairId}", which does not exist`,
      );
      if (!counterpart) continue;
      assert.equal(
        counterpart.definition.pairId,
        id,
        `Pair link between "${id}" and "${pairId}" must be reciprocal`,
      );
      assert.notEqual(
        counterpart.definition.appearance,
        appearance,
        `Paired themes "${id}" and "${pairId}" must have opposite appearances`,
      );
    }
    assert.ok(pairCount >= 14, "Expected at least 7 light/dark pairs (14 paired themes)");
  });

  it("emits every required --st-* CSS variable for all 20 built-in themes", () => {
    for (const entry of catalog) {
      const vars = themeToCssVars(entry.resolved);
      for (const varName of REQUIRED_CSS_VAR_NAMES) {
        const value = vars[varName];
        assert.equal(
          typeof value,
          "string",
          `${entry.definition.id} missing CSS var ${varName}`,
        );
        assert.ok(
          value.trim().length > 0,
          `${entry.definition.id} has empty CSS var ${varName}`,
        );
        assert.ok(
          isSafeCssValue(value),
          `${entry.definition.id} produced unsafe CSS var ${varName}: ${value}`,
        );
      }
    }
  });
});

describe("minimal 8-color single-file theme derivation", () => {
  it("auto-derives every HUD, keycap, typography, and UI token from palette + appearance alone", () => {
    const minimalDark: ThemeDefinition = {
      schemaVersion: 1,
      id: "minimal-night",
      name: "Minimal Night",
      appearance: "dark",
      palette: {
        bg: "#12131a",
        surface: "#1f2230",
        fg: "#eef0f8",
        fgMuted: "#9aa0b8",
        accent: "#cba6f7",
        accentSecondary: "#60a5fa",
        border: "rgba(238, 240, 248, 0.14)",
        danger: "#f87171",
      },
    };

    const validated = validateTheme(minimalDark);
    assert.equal(validated.ok, true);
    if (!validated.ok) return;

    const resolved = resolveTheme(validated.theme);
    assert.equal(resolved.hud.surfaceMode, "translucent");
    assert.ok(resolved.hud.ageMinOpacity >= 0.25);
    assert.equal(resolved.ui.accentFg, "#11111b");
    assert.equal(resolved.keycap.badge.fg, "#11111b");

    const vars = themeToCssVars(resolved);
    assert.equal(Object.keys(vars).length, REQUIRED_CSS_VAR_NAMES.length);
    for (const key of REQUIRED_CSS_VAR_NAMES) {
      assert.ok(vars[key].trim().length > 0, `Derived ${key} should be non-empty`);
    }
  });

  it("chooses crisp white foreground ink on deep dark accents", () => {
    const minimalLight = createMinimalThemeTemplate({
      id: "minimal-day",
      name: "Minimal Day",
      appearance: "light",
      palette: {
        accent: "#0969da",
        danger: "#cf222e",
      },
    });
    const validated = validateTheme(minimalLight);
    assert.equal(validated.ok, true);
    if (!validated.ok) return;

    const resolved = resolveTheme(validated.theme);
    assert.equal(resolved.ui.accentFg, "#ffffff");
    assert.equal(resolved.hud.dangerFg, "#ffffff");
  });
});

describe("CSS value sanitizer and validation diagnostics", () => {
  it("rejects CSS injection vectors and ASCII control characters", () => {
    const maliciousValues = [
      "#fff; background: red",
      "red } body { display: none",
      "url(https://evil.example/a.png)",
      "URL (javascript:alert(1))",
      "expression(alert(1))",
      "@import 'evil.css'",
      "</style><script>alert(1)</script>",
      "javascript:alert(1)",
      "#ffffff\ncolor:red",
      "#ffffff\x00",
      "#ffffff\t",
      "",
      "   ",
    ];

    for (const bad of maliciousValues) {
      assert.equal(
        isSafeCssValue(bad),
        false,
        `Expected sanitizer to reject: ${JSON.stringify(bad)}`,
      );

      const candidate = createMinimalThemeTemplate({
        palette: { bg: bad },
      });
      const result = validateTheme(candidate);
      assert.equal(
        result.ok,
        false,
        `Expected validateTheme to reject palette.bg=${JSON.stringify(bad)}`,
      );
    }
  });

  it("accepts valid complex CSS values", () => {
    const validValues = [
      "#1e1e2e",
      "rgba(30, 30, 46, 0.9)",
      "hsl(240 21% 15%)",
      "oklch(0.24 0.03 280)",
      "0 2px 0 #181825, 0 3px 8px rgba(0, 0, 0, 0.35)",
      'system-ui, -apple-system, "Segoe UI", sans-serif',
      "color-mix(in srgb, #cba6f7 20%, transparent)",
      "transparent",
    ];

    for (const good of validValues) {
      assert.equal(
        isSafeCssValue(good),
        true,
        `Expected sanitizer to accept: ${good}`,
      );
    }
  });

  it("allows normal punctuation in metadata strings while still blocking control chars and '</'", () => {
    const validWithPunctuation = createMinimalThemeTemplate({
      $schema: "https://example.com/theme.schema.json?v=1;strict=1",
      id: "high-contrast-pro",
      name: "Studio {Pro}; Dark",
      author: "Jane; Doe",
      description: "High contrast; easy on the eyes",
      family: "Studio {Pro}",
      tags: ["high;contrast", "{v1}"],
    });

    const okResult = validateTheme(validWithPunctuation);
    assert.equal(
      okResult.ok,
      true,
      `Expected metadata punctuation to pass: ${okResult.ok ? "" : okResult.errors.join("; ")}`,
    );

    // Metadata still rejects ASCII control chars and `</`
    const badMetadataCases: Array<Partial<ThemeDefinition>> = [
      { description: "Line 1\nLine 2" },
      { description: "Sneaky </style> tag" },
      { name: "Bad\x00Name" },
      { author: "Author </script>" },
      { family: "Family\tTab" },
      { $schema: "https://example.com/</schema>" },
      { tags: ["ok", "bad</tag>"] },
    ];

    for (const overrides of badMetadataCases) {
      const candidate = createMinimalThemeTemplate(overrides);
      const res = validateTheme(candidate);
      assert.equal(
        res.ok,
        false,
        `Expected unsafe metadata to fail: ${JSON.stringify(overrides)}`,
      );
    }

    // CSS token values remain strictly protected against `;`, `url (`, and `javascript:`
    const badCssTokenCandidates: ThemeDefinition[] = [
      createMinimalThemeTemplate({
        hud: { bg: "#111; position: fixed" },
      }),
      createMinimalThemeTemplate({
        keycap: { bg: "url (https://evil.example/a.png)" },
      }),
      createMinimalThemeTemplate({
        ui: { accent: "javascript:alert(1)" },
      }),
    ];

    for (const candidate of badCssTokenCandidates) {
      const res = validateTheme(candidate);
      assert.equal(
        res.ok,
        false,
        `Expected strict CSS token validation to fail for ${JSON.stringify(candidate)}`,
      );
    }
  });

  it("reports clear field-level errors on malformed theme schemas", () => {
    const invalid = {
      schemaVersion: 2,
      id: "../Evil Theme",
      name: "",
      appearance: "neon",
      palette: {
        bg: "#000",
      },
      hud: {
        surfaceMode: "chrome",
        ageFadeStep: 2,
        ageMinOpacity: 0,
      },
      typography: {
        keycapWeight: 9999,
      },
    };

    const result = validateTheme(invalid);
    assert.equal(result.ok, false);
    if (result.ok) return;

    const combined = result.errors.join("\n");
    assert.match(combined, /schemaVersion/);
    assert.match(combined, /id/);
    assert.match(combined, /name/);
    assert.match(combined, /appearance/);
    assert.match(combined, /palette\.surface/);
    assert.match(combined, /hud\.surfaceMode/);
    assert.match(combined, /hud\.ageFadeStep/);
    assert.match(combined, /hud\.ageMinOpacity/);
    assert.match(combined, /typography\.keycapWeight/);
  });
});

describe("registry helpers, JSON schema, and document applier", () => {
  it("merges custom themes cleanly and overrides matching IDs", () => {
    const builtin = buildBuiltinRegistry(loadBuiltinFilesFromDisk());
    const customDef = createMinimalThemeTemplate({
      id: "solar-flare",
      name: "Solar Flare",
      appearance: "dark",
    });
    const customOverrideDef = createMinimalThemeTemplate({
      id: "dracula",
      name: "Dracula Remix",
      appearance: "dark",
    });

    const merged = mergeThemeCatalog(builtin, [
      { definition: customDef, resolved: resolveTheme(customDef), source: "custom" },
      {
        definition: customOverrideDef,
        resolved: resolveTheme(customOverrideDef),
        source: "custom",
      },
    ]);

    assert.equal(merged.length, builtin.length + 1);
    assert.equal(findThemeById("dracula", merged)?.definition.name, "Dracula Remix");
    assert.equal(findThemeById("dracula", merged)?.source, "custom");
    assert.equal(findThemeById("solar-flare", merged)?.source, "custom");
    assert.equal(isBuiltinThemeId("dracula", builtin), true);
    assert.equal(isBuiltinThemeId("solar-flare", builtin), false);
    assert.equal(isBuiltinThemeId(DEFAULT_DARK_THEME_ID), true);
    assert.equal(isBuiltinThemeId(DEFAULT_LIGHT_THEME_ID), true);
    assert.equal(getDefaultTheme("dark").definition.appearance, "dark");
    assert.equal(getDefaultTheme("light").definition.appearance, "light");
  });

  it("ships a valid draft-07 theme.schema.json matching required fields", () => {
    const schemaRaw = readFileSync(join(THEMES_DIR, "theme.schema.json"), "utf8");
    const schema = JSON.parse(schemaRaw) as {
      $schema: string;
      required: string[];
      properties: {
        appearance: { enum: string[] };
        hud: { properties: { surfaceMode: { enum: string[] } } };
      };
    };

    assert.equal(schema.$schema, "http://json-schema.org/draft-07/schema#");
    assert.deepEqual(schema.required, [
      "schemaVersion",
      "id",
      "name",
      "appearance",
      "palette",
    ]);
    assert.deepEqual(schema.properties.appearance.enum, ["light", "dark"]);
    assert.deepEqual(schema.properties.hud.properties.surfaceMode.enum, [
      "native-glass",
      "translucent",
      "solid",
    ]);
  });

  it("applies every --st-* token and root dataset attribute via applyThemeToDocument", () => {
    const styleProps = new Map<string, string>();
    const fakeRoot = {
      dataset: {} as Record<string, string>,
      style: {
        colorScheme: "",
        setProperty(name: string, value: string) {
          styleProps.set(name, value);
        },
      },
    };

    const previousDocument = (globalThis as { document?: unknown }).document;
    (globalThis as { document?: unknown }).document = {
      documentElement: fakeRoot,
    };

    try {
      const def = createMinimalThemeTemplate({
        id: "mock-check",
        name: "Mock Check",
        appearance: "light",
        hud: { surfaceMode: "solid" },
      });
      applyThemeToDocument(resolveTheme(def), { syncNativeSurface: false });

      assert.equal(fakeRoot.dataset.theme, "mock-check");
      assert.equal(fakeRoot.dataset.themeAppearance, "light");
      assert.equal(fakeRoot.dataset.hudSurface, "solid");
      assert.equal(fakeRoot.style.colorScheme, "light");
      assert.equal(styleProps.size, REQUIRED_CSS_VAR_NAMES.length);
      for (const name of REQUIRED_CSS_VAR_NAMES) {
        assert.ok(styleProps.has(name), `Expected setProperty(${name})`);
      }
    } finally {
      if (previousDocument === undefined) {
        delete (globalThis as { document?: unknown }).document;
      } else {
        (globalThis as { document?: unknown }).document = previousDocument;
      }
    }
  });

  it("parses HUD CSS corner radii cleanly for native macOS window masking", () => {
    assert.equal(parsePixelRadius("25px"), 25);
    assert.equal(parsePixelRadius(" 12.5PX "), 12.5);
    assert.equal(parsePixelRadius("0"), 0);
    assert.equal(parsePixelRadius("0px"), 0);
    assert.equal(parsePixelRadius("0%"), 0);
    assert.equal(parsePixelRadius("1.5rem"), 24);
    assert.equal(parsePixelRadius("50%"), 9999);
    assert.equal(parsePixelRadius("999px"), 999);
    assert.equal(parsePixelRadius("auto"), undefined);
    assert.equal(parsePixelRadius("12px 24px"), undefined);
  });

  it("keeps outer CSS box-shadow and backdrop-filter off the frameless HUD root", () => {
    const hudSource = readFileSync(join(THEMES_DIR, "..", "HudWindow.vue"), "utf8");
    assert.equal(
      hudSource.includes("var(--st-hud-shadow)"),
      false,
      "HudWindow.vue must not paint outer var(--st-hud-shadow) into the 100% frameless viewport corners",
    );
    assert.equal(
      hudSource.includes("backdrop-filter"),
      false,
      "HudWindow.vue must not apply CSS backdrop-filter on the standalone HUD webview",
    );
  });
});
