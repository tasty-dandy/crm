import { describe, expect, test } from "vitest";
import type { Field } from "../../api/types/Field.ts";
import type { Specialization } from "../../api/types/Specialization.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { leftBy, type RowValues, singlesOf, withTick } from "./onlyOne.ts";

const field = (key: string, more: Partial<Field> = {}) =>
  ({ id: key, key, labels: { fr: key }, type: "boolean", multiple: false, formula: null, numbering: null, archived_at: null, ...more }) as Field;
const schema = (target: string, fields: Field[]) => ({ id: target, target, fields, lists: [], norms: [] }) as unknown as ExtendedSchema;
const one = { only_one: true };
const schemas = [
  schema("rows", [
    field("billing", { ...one, always_one: true }),
    field("delivery", one),
    field("old", { ...one, archived_at: "2026-01-01T00:00:00Z" }),
    field("note", { type: "text" }),
  ]),
  schema("site", [field("main", { ...one, always_one: true }), field("code", { type: "text" })]),
];
const site = (extended: Specialization["extended"], more: Partial<Specialization> = {}) =>
  ({ key: "site", labels: {}, table: "site", active: true, row: "1", extended, ...more }) as Specialization;
const row = (extended: RowValues["extended"], ...specializations: Specialization[]) => ({ extended, specializations });

describe("what a single row of each record has", () => {
  test("is told of the fields in use, and of the specializations that apply", () => {
    const told = (of: RowValues) => singlesOf("rows", schemas, of).map(({ name, ticked }) => [name, ticked]);
    expect(told(row({ billing: true, old: true }, site({ main: true })))).toEqual([
      ["billing", true],
      ["delivery", false],
      ["site.main", true],
    ]);
    expect(told(row({}, site({}, { active: false })))).toHaveLength(2);
  });

  test("goes to another row, that keeps the rest of what it has", () => {
    const given = row({ note: "ici", old: true }, site({ code: "A" }));
    const singles = singlesOf("rows", schemas, given);
    const sent = (name: string) => withTick("rows", schemas, given, singles.find((one) => one.name === name)!);
    expect(sent("billing")).toEqual({ extended: { note: "ici", billing: true }, specializations: {} });
    expect(sent("site.main")).toEqual({
      extended: { note: "ici" },
      specializations: { site: { code: "A", main: true } },
    });
  });

  test("is left to another row only when one always has it", () => {
    const left = (of: RowValues, others: RowValues[]) =>
      leftBy("rows", schemas, of, others).map(({ name, rows }) => [name, rows.length]);
    const all = row({ billing: true, delivery: true }, site({ main: true }));
    // Only a row with the specialization can have what is in it.
    expect(left(all, [row({}), row({}, site({}))])).toEqual([["billing", 2], ["site.main", 1]]);
    expect(left(all, [row({}, site({}, { row: null }))])).toEqual([["billing", 1]]);
    expect(left(all, [])).toEqual([]);
    expect(left(row({ delivery: true }), [row({})])).toEqual([]);
  });
});
