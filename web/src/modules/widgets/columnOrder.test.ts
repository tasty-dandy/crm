import { expect, test } from "vitest";
import { columnOrder } from "./columnOrder.ts";

test("the values follow their column before they are read again", () => {
  expect(columnOrder(["B", "A"], ["A", "B"])).toEqual([1, 0]);
  expect(columnOrder(["A", "New"], ["A"])).toEqual([0, -1]);
  expect(columnOrder(["B"], ["A", "B"])).toEqual([1]);
});

test("two columns of the same name are told apart", () => {
  expect(columnOrder(["A", "A"], ["A", "A"])).toEqual([0, 1]);
});

test("a column without a name keeps its place", () => {
  expect(columnOrder(["A", "Sum"], ["A", ""])).toEqual([0, 1]);
});
