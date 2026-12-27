import type { AccountDetail } from "../../api/types/AccountDetail.ts";
import type { Address } from "../../api/types/Address.ts";
import type { Change } from "../../api/types/Change.ts";
import type { Event } from "../../api/types/Event.ts";
import type { Field } from "../../api/types/Field.ts";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import type { SchemaDetail } from "../../api/types/SchemaDetail.ts";
import type { Status } from "../../api/types/Status.ts";
import type { IconName } from "../../ui/Icon.tsx";
import type { Color } from "../../ui/tiles.tsx";
import { type Values, valueText } from "../schemas/values.ts";
import { OWN_FIELDS, OWN_KEYS, type OwnField, STATUSES } from "./labels.ts";

/** What is needed to put names on the ids found in the data. */
export interface Names {
  schemas: SchemaDetail[];
  /** Properties of accounts, archived ones included. */
  fields: Field[];
  member: (id: string) => string;
  addressType: (key: string) => string;
}

export interface Difference {
  key: string;
  label: string;
  /** What changed, ready to be shown. */
  text: string;
}

export function same(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (typeof a !== "object" || typeof b !== "object" || !a || !b) return false;
  if (Array.isArray(a) !== Array.isArray(b)) return false;
  const [left, right] = [a as Record<string, unknown>, b as Record<string, unknown>];
  const keys = new Set([...Object.keys(left), ...Object.keys(right)]);
  return [...keys].every((key) => same(left[key], right[key]));
}

function shortened(text: string): string {
  return text.length > 80 ? `${text.slice(0, 79)}…` : text;
}

function arrow(before: string | null, after: string | null): string {
  return `${shortened(before ?? "vide")} → ${shortened(after ?? "vide")}`;
}

function ownText(key: OwnField, value: JsonValue | undefined, names: Names): string | null {
  if (typeof value !== "string") return null;
  if (key === "status") return STATUSES[value as Status];
  if (key === "assigned_user_id") return names.member(value);
  return value;
}

function ownDifferences(before: Values, after: Values, names: Names): Difference[] {
  return OWN_KEYS.filter((key) => !same(before[key] ?? null, after[key] ?? null)).map((key) => ({
    key,
    label: OWN_FIELDS[key],
    text:
      key === "parent_id"
        ? "modifié"
        : arrow(ownText(key, before[key], names), ownText(key, after[key], names)),
  }));
}

function propertyDifference(
  field: Field | undefined,
  before: JsonValue | undefined,
  after: JsonValue | undefined,
  names: Names,
): Difference {
  if (!field) return { key: "", label: "Une propriété supprimée depuis", text: "modifiée" };
  const text = (value: JsonValue | undefined) =>
    value === undefined || value === null ? null : valueText(field, value, names.schemas);
  const [old, current] = [text(before), text(after)];
  return {
    key: `extended.${field.key}`,
    label: field.label,
    // Two lists of the same length.
    text: old === current ? "contenu modifié" : arrow(old, current),
  };
}

/** What changed between two readings of the same account. */
export function differences(before: AccountDetail, after: AccountDetail, names: Names): Difference[] {
  const { extended: old, ...ownBefore } = before;
  const { extended: current, ...ownAfter } = after;
  const result = ownDifferences(ownBefore as unknown as Values, ownAfter as unknown as Values, names);
  for (const field of names.fields) {
    if (!same(old[field.key], current[field.key])) {
      result.push(propertyDifference(field, old[field.key], current[field.key], names));
    }
  }
  return result;
}

export interface Line {
  icon: IconName;
  color: Color;
  /** Follows the name of the author. */
  verb: string;
  details: string[];
}

/** An event of the history, in plain words. */
export function describe(event: Event, names: Names): Line {
  const address = () => {
    const change = event.changes.find((change) => change.table_name === "accounts.addresses");
    const row = (change?.after ?? change?.before) as Address | undefined;
    return row ? [`${names.addressType(row.kind)}, ${row.city}`] : [];
  };
  switch (event.kind) {
    case "account.created":
      return { icon: "plus", color: "blue", verb: "a créé la fiche", details: [] };
    case "account.archived":
      return { icon: "box", color: "orange", verb: "a archivé la fiche", details: [] };
    case "account.restored":
      return { icon: "undo", color: "green", verb: "a restauré la fiche", details: [] };
    case "account.address_added":
      return { icon: "pin", color: "pink", verb: "a ajouté une adresse", details: address() };
    case "account.address_updated":
      return { icon: "pin", color: "pink", verb: "a modifié une adresse", details: address() };
    case "account.address_removed":
      return { icon: "pin", color: "pink", verb: "a retiré une adresse", details: address() };
    case "account.updated": {
      const changed = event.changes.flatMap((change) => changeDifferences(change, names));
      if (changed.length === 1 && changed[0]!.key === "status") {
        const details = [changed[0]!.text];
        return { icon: "check", color: "green", verb: "a changé le statut", details };
      }
      const details = changed.map(({ label, text }) => `${label} : ${text}`);
      return { icon: "pen", color: "purple", verb: "a modifié la fiche", details };
    }
    default:
      return { icon: "pen", color: "purple", verb: "a fait un changement", details: [] };
  }
}

function changeDifferences(change: Change, names: Names): Difference[] {
  const before = (change.before ?? {}) as Values;
  const after = (change.after ?? {}) as Values;
  if (change.table_name === "accounts.accounts") return ownDifferences(before, after, names);
  if (change.table_name !== "accounts.account_extended_values") return [];
  const id = after["field_id"] ?? before["field_id"];
  const field = names.fields.find((field) => field.id === id);
  return [propertyDifference(field, before["value"], after["value"], names)];
}

/** Who did it: a person, or a program using the API. */
export function authorOf(event: Event): string {
  if (event.actor_name) return event.actor_name;
  if (event.actor.startsWith("token:")) return event.actor.slice("token:".length);
  return "Le support du CRM";
}
