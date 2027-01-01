import { expect, test } from "vitest";
import type { ImportField } from "../../api/types/ImportField.ts";
import { goneFrom, type Row, rulesFor, sentTo, withWord, wordsOf } from "./settings.ts";

const field = (name: string, type: ImportField["type"], more: Partial<ImportField> = {}) => ({
  field: name,
  labels: { fr: name },
  type,
  required: false,
  values: [],
  by: [],
  ...more,
});

const row = (name: string, to: string | null = null): Row => ({
  column: { name, field: to, clear: false, form: null, words: {}, by: null },
  read: {
    examples: [],
    proposed: { name, field: null, clear: false, form: null, words: {}, by: null },
    known: false,
    date: "month_day_year",
    number: null,
    unknown: { category: ["Jardin"] },
  },
});

test("a column takes what its new field needs, and nothing of the former one", () => {
  const since = sentTo(row("Date"), field("since", "date"));
  expect(since.column).toMatchObject({ field: "since", form: "month_day_year" });
  const price = sentTo(since, field("price", "number"));
  expect(price.column).toMatchObject({ field: "price", form: "comma" });
  const supplier = field("supplier", "link", { by: [{ key: "name", labels: { fr: "Nom" } }] });
  expect(sentTo(price, supplier).column).toMatchObject({ form: null, by: "name" });
  expect(sentTo(price, undefined).column).toEqual(row("Date").column);
});

test("the words are those of the file, and those that were settled before", () => {
  const category = field("category", "list");
  const before = row("Famille", "category");
  const settled = { ...before, column: withWord(before.column, "Mobilier", "furniture") };
  expect(wordsOf(settled, category)).toEqual(["Jardin", "Mobilier"]);
  expect(wordsOf(settled, field("name", "text"))).toEqual([]);
  expect(withWord(settled.column, "Mobilier", "").words).toEqual({});
});

test("a rule needs all its fields", () => {
  const rule = (...fields: string[]) => ({ labels: { fr: fields.join() }, fields });
  const names = { fr: "", en: "", es: "", de: "", it: "" };
  const rules = [rule("reference"), rule("reference", "color")];
  const product = { name: "product", names, plurals: names, fields: [], rules };
  expect(rulesFor(product, [row("Code", "reference")])).toEqual([rules[0]]);
});

test("the columns that a new file lost are told, unless they went nowhere", () => {
  const before = [row("Code", "reference"), row("Prix", "price"), row("Note")];
  expect(goneFrom(before.map(({ column }) => column), [row("CODE ")])).toEqual(["Prix"]);
});
