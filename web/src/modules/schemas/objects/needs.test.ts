import { expect, test } from "vitest";
import { listsFor, neededBy, wayBetween } from "./needs.ts";

const module = (key: string, ...needs: string[]) => ({ key, labels: { fr: key }, needs });
const modules = [
  module("quotes", "base"),
  module("orders", "quotes"),
  module("invoices", "orders", "quotes"),
  module("letters", "invoices"),
];
const way = (from: string, to: string) =>
  wayBetween(modules, from, to)?.map(({ key }) => key) ?? null;

test("a module leads to those it needs, even through others", () => {
  expect(way("orders", "quotes")).toEqual(["orders", "quotes"]);
  expect(way("letters", "orders")).toEqual(["letters", "invoices", "orders"]);
  // The shortest way.
  expect(way("letters", "quotes")).toEqual(["letters", "invoices", "quotes"]);
});

test("nothing leads the other way, nor to what is unknown", () => {
  expect(way("quotes", "orders")).toBeNull();
  expect(way("base", "quotes")).toBeNull();
  expect(way("orders", "ghost")).toBeNull();
});

test("a circle made before does not last for ever", () => {
  const circle = [module("a", "b"), module("b", "a"), module("c")];
  expect(wayBetween(circle, "a", "c")).toBeNull();
  expect(wayBetween(circle, "a", "a")?.map(({ key }) => key)).toEqual(["a"]);
});

test("those that need a module", () => {
  expect(neededBy(modules, "quotes").map(({ key }) => key)).toEqual(["orders", "invoices"]);
  expect(neededBy(modules, "letters")).toEqual([]);
});

test("a field has the lists of its module, and of those that it needs", () => {
  const lists = [
    { key: "industries", module: null },
    { key: "stages", module: "orders" },
    { key: "reasons", module: "quotes" },
    { key: "papers", module: "letters" },
  ];
  const offered = (module: string) => listsFor(lists, modules, module).map(({ key }) => key);
  expect(offered("orders")).toEqual(["stages", "reasons"]);
  expect(offered("quotes")).toEqual(["industries", "reasons"]);
  expect(offered("base")).toEqual(["industries"]);
  expect(listsFor(lists, [module("orders", "base")], "orders").map(({ key }) => key)).toEqual([
    "industries",
    "stages",
  ]);
});
