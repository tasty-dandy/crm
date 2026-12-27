import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react()],
  // The server only lets the page load files, not embedded data.
  build: { assetsInlineLimit: 0 },
  test: { include: ["src/**/*.test.ts"], setupFiles: ["src/i18n/french.setup.ts"] },
  server: { proxy: { "/api": "http://127.0.0.1:3000" } },
});
