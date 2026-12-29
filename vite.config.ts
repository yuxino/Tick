import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// @ts-expect-error process is a nodejs global
const host = process.env.TAURI_DEV_HOST;
const webviewTargets = ["chrome105", "safari16"];

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  build: {
    target: webviewTargets,
    cssTarget: webviewTargets,
    // Tauri bundles local desktop assets directly; skip unused gzip size reporting.
    reportCompressedSize: false,
  },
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
});
