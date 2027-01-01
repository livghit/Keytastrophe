import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig, type Plugin } from "vite";
import vue from "@vitejs/plugin-vue";

const websiteDir = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(websiteDir, "..");

const BRAND_ASSETS: ReadonlyArray<{ route: string; filePath: string; mime: string }> = [
  {
    route: "keytastrophe-mark.png",
    filePath: path.resolve(repoRoot, "public/keytastrophe-mark.png"),
    mime: "image/png",
  },
  {
    route: "keytastrophe-cover.png",
    filePath: path.resolve(repoRoot, "assets/branding/keytastrophe-cover.png"),
    mime: "image/png",
  },
];

/**
 * Serves and emits the repository's canonical branding assets cleanly at the
 * root of `website/dist/` (for favicon and Open Graph / Twitter cards) without
 * duplicating binary files in git.
 */
function brandAssetsPlugin(): Plugin {
  return {
    name: "keytastrophe-brand-assets",
    configureServer(server) {
      server.middlewares.use((req, res, next) => {
        const cleanUrl = (req.url ?? "").split("?")[0].replace(/^\/+/, "");
        const match = BRAND_ASSETS.find((asset) => asset.route === cleanUrl);
        if (!match || !fs.existsSync(match.filePath)) {
          next();
          return;
        }
        res.setHeader("Content-Type", match.mime);
        fs.createReadStream(match.filePath).pipe(res);
      });
    },
    generateBundle() {
      for (const asset of BRAND_ASSETS) {
        if (!fs.existsSync(asset.filePath)) {
          continue;
        }
        this.emitFile({
          type: "asset",
          fileName: asset.route,
          source: fs.readFileSync(asset.filePath),
        });
      }
    },
  };
}

export default defineConfig({
  root: websiteDir,
  base: "./",
  plugins: [vue(), brandAssetsPlugin()],
  resolve: {
    alias: {
      "@app": path.resolve(repoRoot, "src"),
    },
  },
  server: {
    port: 4174,
    fs: {
      allow: [repoRoot],
    },
  },
  preview: {
    port: 4175,
  },
  build: {
    outDir: path.resolve(websiteDir, "dist"),
    emptyOutDir: true,
    sourcemap: false,
  },
});
