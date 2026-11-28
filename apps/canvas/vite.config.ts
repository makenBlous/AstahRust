import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";

const host = process.env.TAURI_DEV_HOST;
const __dirname = path.dirname(fileURLToPath(import.meta.url));

/** 在纯浏览器 `vite dev` 预览模式下向工作台提供 `examples/` 中的真实项目 JSON 列表 */
function examplesPreviewPlugin(): Plugin {
  return {
    name: "astahrust-examples-preview",
    configureServer(server) {
      server.middlewares.use("/__examples/projects.json", (_req, res) => {
        try {
          const examplesDir = path.resolve(__dirname, "../../examples");
          const files: string[] = [];
          if (fs.existsSync(examplesDir)) {
            for (const entry of fs.readdirSync(examplesDir, { withFileTypes: true })) {
              const full = path.join(examplesDir, entry.name);
              if (entry.isFile() && entry.name.toLowerCase().endsWith(".json")) {
                files.push(full);
              } else if (entry.isDirectory()) {
                for (const sub of fs.readdirSync(full, { withFileTypes: true })) {
                  if (sub.isFile() && sub.name.toLowerCase().endsWith(".json")) {
                    files.push(path.join(full, sub.name));
                  }
                }
              }
            }
          }
          files.sort();
          const items = [];
          for (const fp of files) {
            try {
              const doc = JSON.parse(fs.readFileSync(fp, "utf-8"));
              if (doc && doc.schema_version === 2 && doc.diagrams && doc.elements) {
                items.push({ filePath: fp, project: doc });
              }
            } catch {
              // 忽略非工程格式 JSON
            }
          }
          res.setHeader("Content-Type", "application/json; charset=utf-8");
          res.end(JSON.stringify(items));
        } catch (err) {
          res.statusCode = 500;
          res.end(JSON.stringify({ error: String(err) }));
        }
      });
    },
  };
}

export default defineConfig({
  base: "./",
  plugins: [react(), examplesPreviewPlugin()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      ignored: ["**/src-tauri/**"],
    },
  },
  envPrefix: ["VITE_", "TAURI_ENV_*"],
  build: {
    target:
      process.env.TAURI_ENV_PLATFORM === "windows" ? "chrome105" : "safari13",
    minify: !process.env.TAURI_ENV_DEBUG ? "esbuild" : false,
    sourcemap: !!process.env.TAURI_ENV_DEBUG,
  },
});
