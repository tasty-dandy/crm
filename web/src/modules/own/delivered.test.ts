import { expect, test } from "vitest";
import type { Field } from "../../api/types/Field.ts";
import { ofModule } from "./delivered.ts";

const field = (key: string, name: string, type: string, archived = false) =>
  ({ id: key, key, labels: { fr: name }, type, multiple: false, archived_at: archived ? "2026" : null }) as unknown as Field;
const fields = [field("price", "Prix", "number"), field("unit", "Unité", "text"), field("old", "Ancien", "text", true)];
const extended = { price: 520, unit: "jour", old: "a" };

test("only what the record says otherwise is told", () => {
  const delivered = { name: "Formation", extended: { price: 450, unit: "jour", old: "b" }, changed: true, changed_tables: [] };
  expect(ofModule({ name: "Formation", extended, delivered }, fields, [])).toEqual([
    { key: "price", label: "Prix", text: "450" },
  ]);
  const renamed = { ...delivered, name: "Cours", extended: { price: 520 } };
  expect(ofModule({ name: "Formation", extended, delivered: renamed }, fields, [])).toEqual([
    { key: "", label: "Nom", text: "Cours" },
    { key: "unit", label: "Unité", text: "Non renseigné" },
  ]);
});

test("nothing is told of a record that is as delivered", () => {
  const delivered = { name: "Formation", extended, changed: false, changed_tables: [] };
  expect(ofModule({ name: "Formation", extended, delivered }, fields, [])).toEqual([]);
  expect(ofModule({ name: "Formation", extended, delivered: null }, fields, [])).toEqual([]);
});

test("the tables whose rows are others are told", () => {
  const delivered = { name: "Formation", extended, changed: true, changed_tables: ["steps"] };
  const table = (key: string, name: string) =>
    ({ module: "shop", object: "m_shop.article", key, labels: { fr: name }, table: `m_shop.article__${key}`, kind: "lines" as const, guard: null, host: null,
  own_rights: false,
  can_read: true,
  can_write: true });
  const tables = [table("steps", "Étapes"), table("prices", "Tarifs")];
  expect(ofModule({ name: "Formation", extended, delivered }, fields, [], tables)).toEqual([
    { key: "m_shop.article__steps", label: "Étapes", text: "d'autres lignes" },
  ]);
});
