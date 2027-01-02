import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react()],
  // The server only lets the page load files, not embedded data.
  build: {
    assetsInlineLimit: 0,
    // Two pages: the CRM, and that of the public forms, for those who have no account.
    rolldownOptions: { input: ["index.html", "public-form.html"] },
  },
  test: { include: ["src/**/*.test.ts"], setupFiles: ["src/i18n/french.setup.ts"] },
  server: {
    proxy: {
      "/api": "http://127.0.0.1:3000",
      "/f/": { target: "http://127.0.0.1:3000", bypass: () => "/public-form.html" },
    },
  },
});
