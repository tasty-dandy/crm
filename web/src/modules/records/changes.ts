import type { Change } from "../../api/types/Change.ts";
import type { Event } from "../../api/types/Event.ts";
import type { Field } from "../../api/types/Field.ts";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import type { SchemaDetail } from "../../api/types/SchemaDetail.ts";
import type { IconName } from "../../ui/Icon.tsx";
import type { Color } from "../../ui/tiles.tsx";
import { type Values, valueText } from "../schemas/values.ts";
import type { AnyRecord, RecordKind, Words } from "./kind.ts";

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

/** « before → after ». */
export function arrow(before: string | null, after: string | null): string {
  return `${shortened(before ?? "vide")} → ${shortened(after ?? "vide")}`;
}

function ownDifferences<Key extends string>(
  kind: RecordKind<Key>,
  before: Values,
  after: Values,
  words: Words<Key>,
): Difference[] {
  const text = (key: string, value: JsonValue | undefined) => {
    if (value === undefined || value === null) return null;
    return words.own?.(key as Key, value) ?? String(value);
  };
  return Object.entries<string>({ ...kind.labels, ...kind.past })
    .filter(([key]) => !same(before[key] ?? null, after[key] ?? null))
    .map(([key, label]) => {
      if (kind.opaque?.includes(key as Key)) return { key, label, text: "modifié" };
      return { key, label, text: arrow(text(key, before[key]), text(key, after[key])) };
    });
}

function propertyDifference(
  field: Field | undefined,
  before: JsonValue | undefined,
  after: JsonValue | undefined,
  schemas: SchemaDetail[],
): Difference {
  if (!field) return { key: "", label: "Une propriété supprimée depuis", text: "modifiée" };
  const text = (value: JsonValue | undefined) =>
    value === undefined || value === null ? null : valueText(field, value, schemas);
  const [old, current] = [text(before), text(after)];
  return {
    key: `extended.${field.key}`,
    label: field.label,
    // Two lists of the same length.
    text: old === current ? "contenu modifié" : arrow(old, current),
  };
}

/** What changed between two readings of the same record. */
export function differences<Key extends string>(
  kind: RecordKind<Key>,
  before: AnyRecord,
  after: AnyRecord,
  words: Words<Key>,
): Difference[] {
  const own = (record: AnyRecord) => record as unknown as Values;
  return [
    ...ownDifferences(kind, own(before), own(after), words),
    ...words.fields
      .filter(({ key }) => !same(before.extended[key], after.extended[key]))
      .map((field) =>
        propertyDifference(field, before.extended[field.key], after.extended[field.key], words.schemas),
      ),
  ];
}

export interface Line {
  icon: IconName;
  color: Color;
  /** Follows the name of the author. */
  verb: string;
  details: string[];
}

/** What changed in the record itself or in its properties. */
export function changedFields<Key extends string>(
  kind: RecordKind<Key>,
  event: Event,
  words: Words<Key>,
): Difference[] {
  return event.changes.flatMap((change: Change) => {
    const before = (change.before ?? {}) as Values;
    const after = (change.after ?? {}) as Values;
    if (change.table_name === `${kind.name}.${kind.name}`) {
      return ownDifferences(kind, before, after, words);
    }
    if (change.table_name !== kind.values) return [];
    const id = after["field_id"] ?? before["field_id"];
    const field = words.fields.find((field) => field.id === id);
    return [propertyDifference(field, before["value"], after["value"], words.schemas)];
  });
}

/** The row of a table an event is about, as it became or as it was. */
export function rowOf<Row>(event: Event, table: string): { before?: Row; after?: Row } {
  const change = event.changes.find((change) => change.table_name === table);
  return {
    before: (change?.before ?? undefined) as Row | undefined,
    after: (change?.after ?? undefined) as Row | undefined,
  };
}

/** An event all types of record have, in plain words. */
export function describeCommon<Key extends string>(
  kind: RecordKind<Key>,
  event: Event,
  words: Words<Key>,
): Line {
  switch (event.kind) {
    case `${kind.one}.created`:
      return { icon: "plus", color: "blue", verb: "a créé la fiche", details: [] };
    case `${kind.one}.archived`:
      return { icon: "box", color: "orange", verb: "a archivé la fiche", details: [] };
    case `${kind.one}.restored`:
      return { icon: "undo", color: "green", verb: "a restauré la fiche", details: [] };
    case `${kind.one}.updated`: {
      const details = changedFields(kind, event, words).map(
        ({ label, text }) => `${label} : ${text}`,
      );
      return { icon: "pen", color: "purple", verb: "a modifié la fiche", details };
    }
    default:
      return { icon: "pen", color: "purple", verb: "a fait un changement", details: [] };
  }
}

/** Who did it: a person, or a program using the API. */
export function authorOf(event: Event): string {
  if (event.actor_name) return event.actor_name;
  if (event.actor.startsWith("token:")) return event.actor.slice("token:".length);
  if (event.actor === "migration") return "Une mise à jour du CRM";
  return "Le support du CRM";
}
