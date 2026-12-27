import { defineConfig } from "@playwright/test";
import { DATABASE_URL, PROGRAM, PUBLIC_URL } from "./e2e/environment.ts";

const { pathname } = new URL(DATABASE_URL);
const database = pathname.slice(1);

/** The tests use the real program, with a database of its own. */
export default defineConfig({
  testDir: "e2e",
  fullyParallel: true,
  forbidOnly: Boolean(process.env["CI"]),
  reporter: "list",
  use: {
    baseURL: PUBLIC_URL,
    locale: "fr-FR",
    timezoneId: "Europe/Paris",
    trace: "off",
    screenshot: "only-on-failure",
    contextOptions: { reducedMotion: "reduce" },
  },
  webServer: {
    command: [
      `psql "$SOURCE_URL" -q -c "DROP DATABASE IF EXISTS ${database} WITH (FORCE)" -c "CREATE DATABASE ${database}"`,
      `exec ${PROGRAM} serve --listen ${new URL(PUBLIC_URL).host}`,
    ].join(" && "),
    env: { DATABASE_URL, SOURCE_URL: process.env["DATABASE_URL"] ?? "", RUST_LOG: "warn" },
    url: `${PUBLIC_URL}/health`,
  },
});
