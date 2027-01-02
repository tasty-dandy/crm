import { expect, test } from "vitest";
import type { Field } from "../../api/types/Field.ts";
import type { TransactionStep } from "../../api/types/TransactionStep.ts";
import type { TransactionTrialRow } from "../../api/types/TransactionTrialRow.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { triedRow } from "./trial.ts";

const LINES = "m_sales.order__lines";
const ORDER = "m_sales.order";
const field = (key: string, name: string, type: Field["type"]) =>
  ({ key, labels: { fr: name }, type, multiple: false, archived_at: null, list: null }) as unknown as Field;
const schema = (target: string, fields: Field[]) =>
  ({ target, archived_at: null, fields }) as unknown as ExtendedSchema;
const SCHEMAS = [
  schema(ORDER, [field("number", "Numéro", "text"), field("day", "Date", "date")]),
  schema(LINES, [field("quantity", "Quantité", "number"), field("article", "Article", "text")]),
];
const step = (table: string, key: string[]): TransactionStep => ({ table, action: "upsert", key, script: "" });
const STEPS = [step(ORDER, ["number"]), step(LINES, ["article"])];
const row = (more: Partial<TransactionTrialRow>): TransactionTrialRow => ({
  step: 2,
  table: LINES,
  effect: "added",
  hidden: false,
  before: null,
  after: null,
  ...more,
});
const shown = (more: Partial<TransactionTrialRow>) => {
  const { title, values } = triedRow(row(more), STEPS, SCHEMAS, (_, key, value) => (key === "assigned_user_id" ? `Membre ${value as string}` : undefined));
  return [title, ...values.map(({ label, text }) => `${label} ${text}`)];
};

test("a row that is added has all its values, and a changed one only what changes", () => {
  const order = { step: 1, table: ORDER };
  const after = { name: "Commande C-1", assigned_user_id: "7", number: "C-1", day: "2026-12-30" };
  expect(shown({ ...order, after })).toEqual([
    "Commande C-1",
    "Responsable Membre 7",
    "Numéro C-1",
    "Date 30 décembre 2026",
  ]);
  const before = { ...after, name: "Commande", day: null };
  expect(shown({ ...order, effect: "changed", before, after })).toEqual([
    "Commande C-1",
    "Nom Commande → Commande C-1",
    "Date vide → 30 décembre 2026",
  ]);
  expect(shown({ ...order, effect: "archived", before: after, after })).toEqual(["Commande C-1"]);
});

test("a row of a linked table is told by its key", () => {
  expect(shown({ after: { quantity: 2, article: "Lampe" } })).toEqual(["Lampe", "Quantité 2"]);
  expect(shown({ effect: "removed", before: { quantity: 1, article: "Cadre" } })).toEqual(["Cadre", "Quantité 1"]);
  // Nothing of what someone does not see.
  expect(shown({ effect: "removed", hidden: true })).toEqual([null]);
});

test("someone is told by their whole name, and an address by its own fields", () => {
  const contact = { step: 1, table: "contacts", after: { first_name: "Ada", last_name: "Byron" } };
  expect(shown(contact)).toEqual(["Ada Byron"]);
  const address = { table: "accounts.addresses", after: { kind: "billing", city: "Lyon" } };
  expect(shown(address)).toEqual(["billing", "Ville Lyon"]);
});
