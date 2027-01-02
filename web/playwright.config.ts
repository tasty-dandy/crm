import { tmpdir } from "node:os";
import { join } from "node:path";
import { defineConfig } from "@playwright/test";
import { DATABASE_URL, NO_ADDRESSES, PROGRAM, PUBLIC_URL } from "./e2e/environment.ts";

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
      `psql "$SOURCE_URL" -q -v ON_ERROR_STOP=1 -v name=${database} -f e2e/empty.sql`,
      `exec ${PROGRAM} serve --listen ${new URL(PUBLIC_URL).host}`,
    ].join(" && "),
    env: {
      DATABASE_URL,
      SOURCE_URL: process.env["DATABASE_URL"] ?? "",
      CRM_FILES: join(tmpdir(), "crm-e2e-files"),
      // Nothing answers there: the tests never ask the public service.
      CRM_ADDRESS_URL: NO_ADDRESSES,
      RUST_LOG: "warn",
    },
    url: `${PUBLIC_URL}/health`,
  },
});
