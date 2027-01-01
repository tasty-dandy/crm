import { expect, test } from "vitest";
import type { ExposedColumn } from "../../api/types/ExposedColumn.ts";
import type { ExposedObject } from "../../api/types/ExposedObject.ts";
import {
  byModule,
  draftOf,
  endingOf,
  inputOf,
  isSame,
  lost,
  personalOut,
  waiting,
  withColumn,
  withObject,
} from "./exposure.ts";

const column = (key: string | null, more: Partial<ExposedColumn> = {}): ExposedColumn => ({
  key,
  labels: { fr: key ?? "Identifiant" },
  table: null,
  several: false,
  personal: false,
  included: true,
  is_new: false,
  ...more,
});

const object = (name: string, more: Partial<ExposedObject> = {}): ExposedObject => ({
  object: name,
  labels: { fr: name },
  module: null,
  exposed: true,
  with: [],
  lists: [],
  columns: [
    column(null),
    column(`${name}.job`),
    column(`${name}.name`, { personal: true, included: false }),
  ],
  ...more,
});

const objects = [object("account", { exposed: false }), object("contact")];
const before = draftOf(objects);

test("every column is said, but an identifier", () => {
  expect(inputOf(objects, before)).toEqual({
    objects: [{ object: "contact", included: ["contact.job"], excluded: ["contact.name"] }],
  });
});

test("a choice taken back changes nothing", () => {
  const more = withColumn(before, "contact", "contact.job", false);
  expect(isSame(objects, more, before)).toBe(false);
  expect(isSame(objects, withColumn(more, "contact", "contact.job", true), before)).toBe(true);
  // Nothing comes out of it, whatever is ticked inside.
  expect(isSame(objects, withColumn(before, "account", "account.job", false), before)).toBe(true);
});

test("what tells who someone is is told before it comes out, then after", () => {
  const more = withColumn(before, "contact", "contact.name", true);
  const names = (all: { columns: ExposedColumn[] }[]) =>
    all.flatMap(({ columns }) => columns.map(({ key }) => key));
  const first = personalOut(objects, before, more);
  expect([names(first.already), names(first.coming)]).toEqual([[], ["contact.name"]]);
  const then = personalOut(objects, more, more);
  expect([names(then.already), names(then.coming)]).toEqual([["contact.name"], []]);
});

test("what reports would miss is told", () => {
  const without = lost(objects, before, withObject(before, "contact", false));
  expect(without.objects.map((one) => one.object)).toEqual(["contact"]);
  expect(without.columns).toEqual([]);
  const less = lost(objects, before, withColumn(before, "contact", "contact.job", false));
  expect(less.columns[0]!.columns.map(({ key }) => key)).toEqual(["contact.job"]);
  const more = lost(objects, before, withObject(before, "account", true));
  expect([more.objects, more.columns]).toEqual([[], []]);
});

test("only what is new and stays here waits for a choice", () => {
  const columns = [
    column("contact.stage", { is_new: true }),
    column("contact.nickname", { is_new: true, personal: true, included: false }),
  ];
  const found = waiting([object("contact", { columns })]);
  expect(found[0]!.columns.map(({ key }) => key)).toEqual(["contact.nickname"]);
});

test("the modules of the company come after the program", () => {
  const own = object("m_sales:deal", { module: { fr: "Ventes" } });
  const found = byModule([own, ...objects]).map(({ module, objects }) => [module, objects.length]);
  expect(found).toEqual([
    [null, 2],
    [{ fr: "Ventes" }, 1],
  ]);
});

test("a key that ends soon is told", () => {
  const one = { too_long: false, suspended: false, days_left: 31 };
  expect(endingOf(one)).toBe("fine");
  expect(endingOf({ ...one, days_left: 30 })).toBe("soon");
  expect(endingOf({ ...one, suspended: true })).toBe("suspended");
  expect(endingOf({ ...one, too_long: true, days_left: null })).toBe("too_long");
});
