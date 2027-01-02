import { expect, test } from "vitest";
import { neededBy } from "./needs.ts";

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
