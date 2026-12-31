import { expect, test } from "vitest";
import { branches, inOrder } from "./menu.ts";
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

const under = (name: string, above: string, more: Partial<MenuItem> = {}) => ({
  ...item(name),
  under: above,
  ...more,
});
const told = (...items: MenuItem[]) =>
  branches(inOrder(items)).map(({ item: { name }, inside }) =>
    [name, ...inside.map((one) => one.name)].join(" "),
  );

test("entries go under another one, in their order", () => {
  expect(
    told(item("accounts"), under("b", "accounts", { follows: "a" }), under("a", "accounts"), item("z")),
  ).toEqual(["accounts a b", "z"]);
});

test("one can always be reached, though the entry above is not there", () => {
  expect(told(item("accounts"), under("a", "gone"))).toEqual(["accounts", "a"]);
  // Settings that were put together could have more levels.
  expect(told(item("accounts"), under("a", "accounts"), under("b", "a"))).toEqual([
    "accounts a",
    "b",
  ]);
});

test("a title is only there for what is under it", () => {
  const title = { ...item("sales"), title: true };
  expect(told(title, item("accounts"))).toEqual(["accounts"]);
  expect(told(title, item("accounts"), under("a", "sales"))).toEqual(["sales a", "accounts"]);
});
