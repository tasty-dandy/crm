import { readdirSync, readFileSync } from "node:fs";
import { relative, resolve } from "node:path";
import { expect, test } from "vitest";

const SOURCES = resolve(import.meta.dirname, "..");

/** They change the only thing that they show: there is no line to click. */
const EDITED_FROM_ITS_PAGE = [
  "core/Environments.tsx",
  "core/ServerPage.tsx",
  "modules/records/RecordPage.tsx",
];

test("a line of a list opens with a click, not with a button to edit it", () => {
  const withButton = readdirSync(SOURCES, { recursive: true, encoding: "utf8" })
    .filter((name) => name.endsWith(".tsx"))
    .map((name) => resolve(SOURCES, name))
    .filter((file) => /\{\s*t\.common\.edit\s*\}/.test(readFileSync(file, "utf8")))
    .map((file) => relative(SOURCES, file).replaceAll("\\", "/"));
  // For a list: `Opener`, in `ui/controls.tsx`. For a page: add it above.
  expect(withButton.toSorted()).toEqual(EDITED_FROM_ITS_PAGE);
});
