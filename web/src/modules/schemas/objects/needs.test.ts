import { expect, test } from "vitest";
import { listsFor, neededBy } from "./needs.ts";

const module = (key: string, ...needs: string[]) => ({ key, labels: { fr: key }, needs });
const modules = [
  module("quotes", "base"),
  module("orders", "quotes"),
  module("invoices", "orders", "quotes"),
  module("letters", "invoices"),
];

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
