import { expect, test } from "vitest";
import { countries, moment } from "./format.ts";

test("recent times are told from today", () => {
  const now = new Date(2026, 0, 1, 12, 0);
  const at = (...parts: [number, number, number, number, number]) =>
    moment(new Date(...parts).toISOString(), now);
  expect(at(2026, 0, 1, 12, 0)).toBe("À l'instant");
  expect(at(2026, 0, 1, 9, 5)).toBe("Aujourd'hui, 09:05");
  expect(at(2025, 11, 31, 23, 50)).toBe("Hier, 23:50");
  expect(at(2025, 11, 23, 15, 40)).toBe("23 décembre 2025, 15:40");
});

test("the list of countries only has countries", () => {
  const codes = countries().map(({ value }) => value);
  expect(codes).toEqual(expect.arrayContaining(["FR", "BE", "CH", "US"]));
  expect(codes).not.toContain("EU");
  expect(codes).not.toContain("DD");
  expect(codes.length).toBeGreaterThan(240);
  expect(new Set(countries().map(({ label }) => label)).size).toBe(codes.length);
});
