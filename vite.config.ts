import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import path from "node:path";
export default defineConfig(({ mode }) => ({
  root: mode === "preview" ? path.resolve(__dirname, "preview") : __dirname,
  base: "/",
  publicDir: path.resolve(__dirname, "public"),
  build: {
    outDir: path.resolve(
      __dirname,
      mode === "preview" ? "dist-preview" : "dist",
    ),
    emptyOutDir: true,
    ...(mode === "preview"
      ? {
          rollupOptions: {
            input: {
              home: path.resolve(__dirname, "preview/index.html"),
              demo: path.resolve(__dirname, "preview/demo/index.html"),
              privacy: path.resolve(__dirname, "preview/privacy/index.html"),
              terms: path.resolve(__dirname, "preview/terms/index.html"),
            },
          },
        }
      : {}),
  },
  plugins: [react(), tailwindcss()],
  resolve: {
    alias: [
      ...(mode === "preview"
        ? [
            "@tauri-apps/api/core",
            "@tauri-apps/api/app",
            "@tauri-apps/api/event",
            "@tauri-apps/api/webview",
            "@tauri-apps/plugin-updater",
            "@tauri-apps/plugin-dialog",
          ].map((find) => ({
            find,
            replacement: path.resolve(__dirname, "src/lib/preview-bridge.ts"),
          }))
        : []),
      { find: "@", replacement: path.resolve(__dirname, "src") },
    ],
  },
  server: {
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**"] },
  },
  test: {
    setupFiles: "./src/test-setup.ts",
  },
  clearScreen: false,
}));
