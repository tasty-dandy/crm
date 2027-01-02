/** The steps of a transaction, while someone sets them. */
import type { Field } from "../../api/types/Field.ts";
import type { LinkedTable } from "../../api/types/LinkedTable.ts";
import type { OwnObject } from "../../api/types/OwnObject.ts";
import type { TransactionStep } from "../../api/types/TransactionStep.ts";
import { WRITABLE } from "../../api/types/catalogue.ts";
import { ownTableName } from "../schemas/keys.ts";

/** The name of every record of an object: it is beside its properties. */
export const NAME = "name";
/** The member in charge, that the records of every object have. */
export const IN_CHARGE = "assigned_user_id";
/** What a script reads: the message, then what each step before gave. */
export const EVENT = "event";
export const stepName = (index: number) => `step_${index + 1}`;

export interface Draft extends TransactionStep {
  /** On the screen only: its editor stays the same when it moves. */
  id: number;
}

/** A table that a step can write in. */
export interface Target {
  table: string;
  labels: OwnObject["labels"];
  /** Full name of the object whose records have its rows, for a linked table. */
  parent: string | null;
}

/** What a module needs to write accounts and contacts. */
const BASE = "base";

/** A table of the accounts and the contacts that a step can write in, if it is one. */
export function writable(table: string) {
  const found = Object.entries(WRITABLE).find(([name]) => name === table)?.[1];
  return found && { ...found, byRules: found.parent === null };
}

/**
 * The objects of a module, each one with the tables linked to it. Then the accounts and the
 * contacts, with what goes with them, for a module that needs them.
 */
export function targetsOf(
  module: { key: string; needs: string[] },
  objects: OwnObject[],
  linked: LinkedTable[],
): Target[] {
  const { key, needs } = module;
  const base = Object.entries(WRITABLE).map(([table, { one, parent }]) => ({
    table,
    labels: one,
    parent,
  }));
  const own = objects
    .filter((object) => object.module === key)
    .flatMap((object) => {
      const table = ownTableName(object);
      const its = linked.filter(
        (one) => one.kind === "lines" && one.module === key && one.object === table,
      );
      return [
        { table, labels: object.labels, parent: null },
        ...its.map((one) => ({ table: one.table, labels: one.labels, parent: table })),
      ];
    });
  return needs.includes(BASE) ? [...own, ...base] : own;
}

/**
 * The step before that makes or finds the record of these rows: the last one on its object. One
 * that deletes gives its record to nobody.
 */
export function parentStep(steps: TransactionStep[], index: number, parent: string | null) {
  if (parent === null) return null;
  const found = steps.slice(0, index).findLastIndex((step) => step.table === parent && step.action !== "delete");
  return found < 0 ? null : found;
}

/** Whether this field can tell a record from the others: it has a single value. */
export const isKey = ({ multiple, type, archived_at }: Field) =>
  !multiple && type !== "object" && archived_at === null;

/** Whether the script names this field in what it gives. */
export const gives = (script: string, key: string) =>
  script
    .split(`"${key}"`)
    .slice(1)
    .some((after) => after.trimStart().startsWith(":"));

const quoted = (name: string) => JSON.stringify(name);
const IN_PATH = /^[A-Za-z_]\w*$/;
/** `.numero`, or `["n° client"]`. */
export const pathPart = (name: string) => (IN_PATH.test(name) ? `.${name}` : `[${quoted(name)}]`);

/** What a row of the accounts and the contacts cannot do without. */
const NEEDED: Record<keyof typeof WRITABLE, Record<string, string>> = {
  accounts: { name: "$.event._external_id" },
  "accounts.addresses": { kind: '"billing"', line1: "$.event.line1", city: "$.event.city" },
  contacts: { last_name: "$.event._external_id" },
  "contacts.emails": { kind: '"work"', value: "$.event.email" },
  "contacts.links": { account_id: "$.step_1.id" },
  "contacts.phones": { kind: '"mobile"', value: "$.event.phone" },
};

/** What to start with: a record with its name, or a row for each line of the message. */
export function starter(target: Target, list: string | undefined): string {
  const needed = Object.entries(NEEDED).find(([table]) => table === target.table)?.[1];
  if (needed) {
    const lines = Object.entries(needed).map(([field, value]) => `  ${quoted(field)}: ${value}`);
    return `{\n${lines.join(",\n")}\n}`;
  }
  if (target.parent === null) return `{\n  "name": $.event._external_id\n}`;
  return `[\n  {\n    "$source": $.event${pathPart(list ?? "lines")}\n  }\n]`;
}

/** The first object, then a table linked to it: what most messages need. */
export function nextTarget(steps: TransactionStep[], targets: Target[]): Target | undefined {
  const written = new Set(steps.filter(({ action }) => action !== "delete").map(({ table }) => table));
  const ready = targets.filter(({ parent }) => parent === null || written.has(parent));
  return ready.find(({ table }) => !written.has(table)) ?? ready.at(-1);
}

/** As the server has them. */
export const toSend = (steps: Draft[]): TransactionStep[] =>
  steps.map(({ table, action, key, script, missing }) => ({
    table,
    action,
    key: action === "add" ? [] : key,
    script,
    // What is usual is not said, as in the steps that were set before.
    ...(missing === "delete" && action !== "delete" && { missing }),
  }));

export const draftsOf = (steps: TransactionStep[]): Draft[] =>
  steps.map((step, id) => ({ ...step, id }));
