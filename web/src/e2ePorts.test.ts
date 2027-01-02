import { readdirSync, readFileSync } from "node:fs";
import { expect, test } from "vitest";

const FOLDER = "e2e";

// Two of them run at once: the second CRM could not start.
test("each browser test that starts its own CRM has its own port", () => {
  const files = new Map<string, string[]>();
  for (const file of readdirSync(FOLDER).filter((name) => name.endsWith(".ts"))) {
    const code = readFileSync(`${FOLDER}/${file}`, "utf8");
    const port = /^(?:export )?const (?:ADDRESS|PORT|PUBLIC_URL) = \D*(?:127\.0\.0\.1:)?(\d{4})\b/m.exec(code)?.[1];
    if (port) files.set(port, [...(files.get(port) ?? []), file]);
  }
  expect(files.size).toBeGreaterThan(20);
  expect([...files].filter(([, users]) => users.length > 1)).toEqual([]);
});
