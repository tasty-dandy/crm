import { expect, test } from "vitest";
import { changedMask, maskValues, NO_MASK, sameMask } from "./mask.ts";

test("a field is masked for everyone but some roles", () => {
  const masked = changedMask(NO_MASK, "masked", true)!;
  expect(maskValues(masked)).toEqual({ masked: true, visible_characters: 4 });
  const seen = changedMask(masked, "seen_by.sales", true)!;
  expect(seen.seen_by).toEqual(["sales"]);
  expect(maskValues(seen)).toMatchObject({ "seen_by.sales": true });
  expect(changedMask(seen, "seen_by.sales", false)).toEqual(masked);
  expect(changedMask(seen, "visible_characters", 2)).toMatchObject({ visible_characters: 2 });
  expect(changedMask(seen, "required", true)).toBeNull();
});

test("the order of the roles changes nothing", () => {
  const mask = { masked: true, visible_characters: 4, seen_by: ["a", "b"] };
  expect(sameMask(mask, { ...mask, seen_by: ["b", "a"] })).toBe(true);
  expect(sameMask(mask, { ...mask, seen_by: ["a", "c"] })).toBe(false);
  expect(sameMask(mask, { ...mask, visible_characters: 2 })).toBe(false);
});
