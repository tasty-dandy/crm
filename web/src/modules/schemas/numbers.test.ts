import { afterAll, expect, test } from "vitest";
import type { Culture } from "../../api/types/Culture.ts";
import { load } from "../../i18n/index.ts";
import { readNumber, typedNumber } from "./numbers.ts";

afterAll(() => load("fr-FR"));

test.each<[Culture, Record<string, number | null>]>([
  ["fr-FR", { "1 234,5": 1234.5, "12.5": 12.5, "-3": -3, "1,2,3": null, douze: null }],
  ["en-GB", { "1,234.5": 1234.5, "1,234": 1234, "12,5": 12.5, "1.234": 1.234, "1,23.4": null }],
  ["de-DE", { "1.234,5": 1234.5, "1.234": 1234, "12.5": 12.5, "1,234": 1.234, "1.2,3": null }],
  ["de-AT", { "1.234": 1234, "1 234,5": 1234.5 }],
  ["de-CH", { "1’234.5": 1234.5, "1'234": 1234 }],
])("numbers are read as written in %s", async (culture, expected) => {
  await load(culture);
  for (const [text, value] of Object.entries(expected)) expect(readNumber(text), text).toBe(value);
  for (const value of [0, -1234.5, 0.125, 1234567]) expect(readNumber(typedNumber(value))).toBe(value);
});
