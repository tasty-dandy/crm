import { expect, test } from "vitest";
import type { Field } from "../../../api/types/Field.ts";
import type { Structure } from "../../../api/types/Structure.ts";
import type { StructureTable } from "../../../api/types/StructureTable.ts";
import type { ExtendedSchema } from "../schema.ts";
import { usesOf } from "./uses.ts";

const names = (fr: string) => ({ fr, en: fr, es: fr, de: fr, it: fr });
const table = (
  key: string,
  block: string,
  object: string,
  kind: StructureTable["kind"],
  name: string,
) =>
  ({ key, kind, object, block, names: names(name), one: names(name), read: "", target: key, values: null, fields: [] }) as StructureTable;
const structure: Structure = {
  blocks: [{ key: "base", names: names("Module de base") }],
  tables: [
    table("accounts.accounts", "base", "account", "object", "Comptes"),
    table("contacts.contacts", "base", "contact", "object", "Contacts"),
    table("accounts.industries", "base", "account", "list", "Secteurs"),
    table("m_sales.deal", "sales", "sales:deal", "object", "Opportunités"),
    table("m_sales.base__accounts__contracts", "sales", "account", "part", "Contrats"),
  ],
  links: [
    { key: "f1", kind: "column", from: "m_sales.deal", to: "accounts.industries", field: null, required: false },
  ] as unknown as Structure["links"],
};
const field = { id: "f1", key: "industry", labels: { fr: "Secteur" }, archived_at: null };
const schemas = [
  { id: "s", target: "m_sales.deal", name: "", fields: [field as unknown as Field] },
] as unknown as ExtendedSchema[];

test("each object within reach is told, with what uses it", () => {
  const uses = usesOf(structure, schemas, [], { key: "sales", needs: ["base"] });
  expect(uses.map(({ label, detail }) => [label, detail])).toEqual([
    ["Comptes", "Table liée « Contrats »"],
    ["Contacts", "Rien"],
    ["Secteurs", "Champ « Secteur » (Opportunités)"],
  ]);
});

test("nothing is within reach of a module that needs none", () => {
  const apart = { ...structure, links: [] };
  expect(usesOf(apart, schemas, [], { key: "sales", needs: [] })).toEqual([]);
});

test("a link is told with the object that it leads to", () => {
  const link = { ...field, id: "f2", labels: { fr: "Compte" }, type: "link", target: "accounts.accounts" };
  const linked = [
    { ...schemas[0]!, fields: [link as unknown as Field] },
  ] as unknown as ExtendedSchema[];
  const uses = usesOf({ ...structure, links: [] }, linked, [], { key: "sales", needs: ["base"] });
  expect(uses.map(({ label, detail }) => [label, detail])).toEqual([
    ["Comptes", "Table liée « Contrats »"],
    ["Comptes", "Champ « Compte » (Opportunités)"],
    ["Contacts", "Rien"],
  ]);
  expect(uses[1]!.to).toBe("objets/sales%3Adeal/tables/m_sales.deal/champs/f2");
});
