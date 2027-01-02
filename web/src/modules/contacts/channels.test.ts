import { expect, test } from "vitest";
import { completedRows, newRow, type RowKind } from "./channels.ts";

const rows: RowKind = { type: "work", presets: [], properties: [], schemas: [] };
const other = (value: string, kind = "work") => ({
  kind,
  value,
  extended: {},
  specializations: [],
});
const told = (typed: string[], others: ReturnType<typeof other>[]) =>
  completedRows(
    rows,
    typed.map((value) => ({ ...newRow(rows), value })),
    others,
    ["work", "home"],
  ).map(({ kind, value }) => `${kind} ${value}`);

test("the e-mails of another contact come after those that were typed", () => {
  expect(told(["a@b.fr"], [other("A@b.fr"), other("c@d.fr", "home")])).toEqual([
    "work a@b.fr",
    "home c@d.fr",
  ]);
});

test("an empty line gives its place, and a withdrawn type is not copied", () => {
  expect(told([""], [other("c@d.fr", "gone")])).toEqual(["work c@d.fr"]);
  expect(told([""], [])).toEqual(["work "]);
});
