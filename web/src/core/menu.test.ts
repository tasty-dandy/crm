import { expect, test } from "vitest";
import { inOrder } from "./menu.ts";
import type { MenuItem } from "./module.ts";

const item = (name: string, follows?: string): MenuItem => ({
  path: name,
  label: name,
  icon: "box",
  color: "teal",
  name,
  ...(follows && { follows }),
});
const ordered = (...items: MenuItem[]) => inOrder(items).map(({ name }) => name);

test("an entry comes after the one that it names", () => {
  expect(ordered(item("accounts"), item("contacts"), item("deals"), item("page", "accounts"))).toEqual(
    ["accounts", "page", "contacts", "deals"],
  );
});

test("the others stay where they are", () => {
  expect(ordered(item("accounts"), item("page"), item("objects"))).toEqual([
    "accounts",
    "page",
    "objects",
  ]);
  // What it named is gone.
  expect(ordered(item("accounts"), item("page", "gone"), item("objects"))).toEqual([
    "accounts",
    "page",
    "objects",
  ]);
});

test("entries follow one another, whatever their order", () => {
  expect(ordered(item("c", "b"), item("a"), item("b", "a"), item("d", "a"), item("z"))).toEqual([
    "a",
    "b",
    "c",
    "d",
    "z",
  ]);
});

test("none is lost when they turn in circles", () => {
  expect(ordered(item("a"), item("b", "c"), item("c", "b"))).toEqual(["a", "b", "c"]);
});
