import { expect, test } from "vitest";
import { FIRST, placeAmong, placeOptions, reordered } from "./order.ts";

const siblings = ["a", "b", "c"].map((id) => ({ id, labels: { fr: id.toUpperCase() } }));

test("a place is told by what comes before", () => {
  expect(placeAmong(siblings, "a")).toBe(FIRST);
  expect(placeAmong(siblings, "c")).toBe("b");
  // A new one goes at the end.
  expect(placeAmong(siblings)).toBe("c");
  expect(placeAmong([])).toBe(FIRST);
  expect(placeOptions(siblings, "b").map(({ label }) => label)).toEqual([
    "En premier",
    "Après A",
    "Après C",
  ]);
});

test("moving keeps the order of the others", () => {
  expect(reordered(siblings, "c", FIRST)).toEqual(["c", "a", "b"]);
  expect(reordered(siblings, "a", "c")).toEqual(["b", "c", "a"]);
  expect(reordered(siblings, "b", "a")).toEqual(["a", "b", "c"]);
  expect(reordered(siblings, "new", "a")).toEqual(["a", "new", "b", "c"]);
  expect(reordered(siblings, "a", "gone")).toEqual(["b", "c", "a"]);
});
