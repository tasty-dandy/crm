import { expect, test } from "vitest";
import { moduleKeyFor } from "./keys.ts";
import known from "./keys.json";

// The server makes the same ones for the programs: `crates/modules/schemas/src/keys.rs`.
test.each(Object.entries(known))("the key of the module %j", (name, key) => {
  expect(moduleKeyFor(name)).toBe(key);
});
