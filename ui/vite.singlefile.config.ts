import { existsSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";

import { defineConfig, type Plugin, type ResolvedConfig } from "vite";
import solid from "vite-plugin-solid";

function singleFileBundle(): Plugin {
  let config: ResolvedConfig;

  return {
    name: "cutaway-single-file-bundle",
    configResolved(resolvedConfig) {
      config = resolvedConfig;
    },
    closeBundle() {
      const outputDirectory = join(config.root, config.build.outDir);
      const htmlPath = join(outputDirectory, "index.html");
      const assetsDirectory = join(outputDirectory, "assets");

      if (!existsSync(htmlPath)) {
        this.error("Expected Vite to emit an index.html file.");
        return;
      }

      let html = readFileSync(htmlPath, "utf8");

      html = html.replace(
        /<script type="module" crossorigin src="([^"]+)"><\/script>/g,
        (_tag, sourcePath: string) => {
          const scriptPath = join(outputDirectory, trimLeadingSlash(sourcePath));
          return `<script type="module">\n${readFileSync(scriptPath, "utf8")}\n</script>`;
        },
      );

      html = html.replace(
        /<link rel="stylesheet" crossorigin href="([^"]+)">/g,
        (_tag, sourcePath: string) => {
          const stylesheetPath = join(outputDirectory, trimLeadingSlash(sourcePath));
          return `<style>\n${readFileSync(stylesheetPath, "utf8")}\n</style>`;
        },
      );

      writeFileSync(htmlPath, html);

      if (existsSync(assetsDirectory)) {
        rmSync(assetsDirectory, { recursive: true, force: true });
      }
    },
  };
}

function trimLeadingSlash(value: string): string {
  return value.startsWith("/") ? value.slice(1) : value;
}

export default defineConfig({
  plugins: [solid(), singleFileBundle()],
  build: {
    assetsInlineLimit: Number.MAX_SAFE_INTEGER,
    cssCodeSplit: false,
    emptyOutDir: true,
    outDir: "../crates/cutaway/ui/dist",
    rollupOptions: {
      output: {
        codeSplitting: false,
      },
    },
  },
});
