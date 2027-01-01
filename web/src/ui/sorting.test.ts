import { expect, test } from "vitest";
import { moved } from "./sorting.ts";

const list = ["a", "b", "c"];

test("an item goes before or after any other", () => {
  expect(moved(list, 0, 2)).toEqual(["b", "a", "c"]);
  expect(moved(list, 0, 3)).toEqual(["b", "c", "a"]);
  expect(moved(list, 2, 0)).toEqual(["c", "a", "b"]);
  expect(moved(list, 2, 1)).toEqual(["a", "c", "b"]);
});

test("where it is already, nothing changes", () => {
  expect(moved(list, 1, 1)).toBe(list);
  expect(moved(list, 1, 2)).toBe(list);
});
