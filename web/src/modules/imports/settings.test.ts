import { expect, test } from "vitest";
import type { ImportField } from "../../api/types/ImportField.ts";
import type { ImportPreset } from "../../api/types/ImportPreset.ts";
import {
  fixableIn,
  fixedToSend,
  goneFrom,
  isGivenBy,
  presetsOf,
  type Row,
  rulesFor,
  sentTo,
  winnerOver,
  withWord,
  wordsOf,
} from "./settings.ts";

const field = (name: string, type: ImportField["type"], more: Partial<ImportField> = {}) => ({
  field: name,
  labels: { fr: name },
  type,
  required: false,
  clears: true,
  fixable: false,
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
  const rule = (...fields: string[]) => ({ labels: { fr: fields.join() }, sure: true, fields });
  const names = { fr: "", en: "", es: "", de: "", it: "" };
  const rules = [rule("reference"), rule("reference", "color")];
  const product = { name: "product", names, plurals: names, fields: [], rules, people: false };
  const code = [row("Code", "reference")];
  expect(rulesFor(product, code, {})).toEqual([rules[0]]);
  // What the import says for all counts too, once it is chosen.
  expect(rulesFor(product, code, { color: "red" })).toEqual(rules);
  expect(rulesFor(product, code, { color: "" })).toEqual([rules[0]]);
});

test("the import says what no column does, and the type of an address once there is one", () => {
  const names = { fr: "", en: "", es: "", de: "", it: "" };
  const fields = [
    field("name", "text"),
    field("assigned_user_id", "link", { fixable: true }),
    field("status", "list", { fixable: true }),
    field("addresses.kind", "list", { fixable: true }),
    field("addresses.city", "text"),
  ];
  const account = { name: "account", names, plurals: names, fields, rules: [], people: false };
  const offered = (...rows: Row[]) => fixableIn(account, rows).map((one) => one.field);
  expect(offered(row("Nom", "name"))).toEqual(["assigned_user_id", "status"]);
  const rows = [row("Ville", "addresses.city"), row("Statut", "status")];
  expect(offered(...rows)).toEqual(["assigned_user_id", "addresses.kind"]);
  const fixed = { status: "customer", "addresses.kind": "billing", assigned_user_id: "" };
  expect(fixedToSend(account, rows, fixed)).toEqual({ "addresses.kind": "billing" });
});

test("the columns that a new file lost are told, unless they went nowhere", () => {
  const before = [row("Code", "reference"), row("Prix", "price"), row("Note")];
  expect(goneFrom(before.map(({ column }) => column), [row("CODE ")])).toEqual(["Prix"]);
});

const offered = (id: string, ...fields: [string, string | null][]): ImportPreset => ({
  id,
  labels: { fr: id },
  fields: fields.map(([name, value]) => ({
    field: name,
    labels: { fr: name },
    value,
    words: {},
    copied: value === null,
    withdrawn: false,
  })),
});

test("a column wins over the preset, then what the import says for all", () => {
  const preset = offered("salon", ["origin", "fair"], ["size", "large"], ["color", "blue"]);
  const rows = [row("Origine", "origin"), row("Note")];
  const winners = preset.fields.map((told) => winnerOver(told, rows, { size: "small", color: "" }));
  expect(winners).toEqual([{ column: "Origine" }, "fixed", null]);
});

test("a preset counts for the rules, but for what it has nothing for", () => {
  const rule = (...fields: string[]) => ({ labels: { fr: fields.join() }, sure: true, fields });
  const rules = [rule("reference", "origin"), rule("reference", "team")];
  const code = [row("Code", "reference")];
  const preset = offered("salon", ["origin", "fair"], ["team", null]);
  expect(rulesFor({ rules }, code, {})).toEqual([]);
  expect(rulesFor({ rules }, code, {}, preset)).toEqual([rules[0]]);
  expect(isGivenBy(preset, field("origin", "list"))).toBe(true);
  expect(isGivenBy(preset, field("team", "text"))).toBe(false);
});

test("the preset of an import stays offered to whoever cannot choose it", () => {
  const [salon, web] = [offered("salon"), offered("web")];
  expect(presetsOf({ presets: [web] }, salon)).toEqual([web, salon]);
  expect(presetsOf({ presets: [web, salon] }, salon)).toEqual([web, salon]);
  expect(presetsOf({ presets: [web] }, null)).toEqual([web]);
});
