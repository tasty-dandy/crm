import { expect, test } from "vitest";
import type { LinkedTable } from "../../api/types/LinkedTable.ts";
import type { OwnObject } from "../../api/types/OwnObject.ts";
import type { TransactionStep } from "../../api/types/TransactionStep.ts";
import { draftsOf, gives, nextTarget, parentStep, starter, targetsOf, toSend, writable } from "./steps.ts";

const labels = { fr: "Commande" };
const order = { id: "1", module: "sales", key: "order", labels, plurals: labels, retention_years: null, retention_from: null };
const table = (module: string, object: string, key: string) => ({
  module,
  object,
  key,
  labels: { fr: key },
  table: `m_${module}.${object.split(".").at(-1)}__${key}`,
  kind: "lines" as const,
  guard: null, host: null,
  own_rights: false,
  can_read: true,
  can_write: true,
});
const ALL: [OwnObject[], LinkedTable[]] = [
  [order, { ...order, id: "2", module: "claims", key: "claim" }],
  [table("sales", "m_sales.order", "lines"), table("sales", "accounts", "contracts"), table("claims", "m_claims.claim", "notes")],
];
const TARGETS = targetsOf({ key: "sales", needs: [] }, ...ALL);
const step = (on: string): TransactionStep => ({ table: on, action: "upsert", key: ["number"], script: "{}" });

test("a step writes in the objects of its module, and in what is linked to them", () => {
  // The contracts of an account have no step that could make the account.
  expect(TARGETS.map(({ table: one, parent }) => [one, parent])).toEqual([
    ["m_sales.order", null],
    ["m_sales.order__lines", "m_sales.order"],
  ]);
  expect(nextTarget([], TARGETS)?.table).toBe("m_sales.order");
  expect(nextTarget([step("m_sales.order")], TARGETS)?.table).toBe("m_sales.order__lines");
  expect(nextTarget([], [])).toBeUndefined();
});

test("a module that needs the accounts and the contacts writes in them too", () => {
  const targets = targetsOf({ key: "sales", needs: ["base"] }, ...ALL);
  const added = targets.slice(TARGETS.length).map(({ table: one, parent }) => [one, parent]);
  expect(added).toContainEqual(["accounts", null]);
  expect(added).toContainEqual(["contacts.emails", "contacts"]);
  const startOf = (name: string) => starter(targets.find((one) => one.table === name)!, "lignes");
  expect(startOf("contacts")).toBe('{\n  "last_name": $.event._external_id\n}');
  expect(gives(startOf("accounts.addresses"), "city")).toBe(true);
  expect([writable("accounts")?.parent, writable("accounts.addresses")?.parent]).toEqual([null, "accounts"]);
  expect(writable("m_sales.order")).toBeUndefined();
});

test("the rows belong to the last step on their object", () => {
  const steps = [step("m_sales.order"), step("m_sales.order"), step("m_sales.order__lines")];
  expect(parentStep(steps, 2, "m_sales.order")).toBe(1);
  expect(parentStep(steps, 0, "m_sales.order")).toBeNull();
  expect(parentStep(steps, 2, null)).toBeNull();
  // One that deletes gives them no record.
  steps[1]!.action = "delete";
  expect(parentStep(steps, 2, "m_sales.order")).toBe(0);
});

test("a script says which fields it gives", () => {
  const script = '{ "number": $.event.number, "day" : "total" }';
  expect(["number", "day", "total"].map((key) => gives(script, key))).toEqual([true, true, false]);
  expect(starter(TARGETS[1]!, "n° ligne")).toContain('$.event["n° ligne"]');
});

test("nothing but the steps is sent, without the key that an addition has no use for", () => {
  const added = { ...step("m_sales.order"), action: "add" as const };
  expect(toSend(draftsOf([added, step("m_sales.order")]))).toEqual([
    { ...added, key: [] },
    step("m_sales.order"),
  ]);
  // What is usual is not said: a step set before is the same.
  const lines = step("m_sales.order__lines");
  const of = (more: Partial<TransactionStep>) => toSend(draftsOf([{ ...lines, ...more }]));
  expect(of({ missing: "keep" })).toEqual([lines]);
  expect(of({ missing: "delete" })).toEqual([{ ...lines, missing: "delete" }]);
  expect(of({ missing: "delete", action: "delete" })).toEqual([{ ...lines, action: "delete" }]);
});
