import type { Change } from "../../api/types/Change.ts";
import type { Event } from "../../api/types/Event.ts";
import type { Field } from "../../api/types/Field.ts";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import type { SchemaDetail } from "../../api/types/SchemaDetail.ts";
import type { IconName } from "../../ui/Icon.tsx";
import type { Color } from "../../ui/tiles.tsx";
import { type Values, valueText } from "../schemas/values.ts";
import type { AnyRecord, RecordKind, Words } from "./kind.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";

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
  return `${shortened(before ?? t.records.empty)} → ${shortened(after ?? t.records.empty)}`;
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
  return Object.entries<string>(kind.labels)
    .filter(([key]) => !same(before[key] ?? null, after[key] ?? null))
    .map(([key, label]) => {
      if (kind.opaque?.includes(key as Key)) return { key, label, text: t.records.fieldChanged };
      return { key, label, text: arrow(text(key, before[key]), text(key, after[key])) };
    });
}

function propertyDifference(
  field: Field | undefined,
  before: JsonValue | undefined,
  after: JsonValue | undefined,
  schemas: SchemaDetail[],
): Difference {
  if (!field) {
    return { key: "", label: t.records.deletedProperty, text: t.records.fieldChanged };
  }
  const text = (value: JsonValue | undefined) =>
    value === undefined || value === null ? null : valueText(field, value, schemas);
  const [old, current] = [text(before), text(after)];
  return {
    key: `extended.${field.key}`,
    label: named(field.labels),
    // Two lists of the same length.
    text: old === current ? t.records.contentChanged : arrow(old, current),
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

/** Start of the names of the columns made for properties. */
const PROPERTY = /^x_/;

/** What changed in the columns of the properties. */
function columnDifferences(
  before: Values,
  after: Values,
  words: Pick<Words<never>, "fields" | "schemas">,
): Difference[] {
  const changed = (column: string) => !same(before[column] ?? null, after[column] ?? null);
  const known = words.fields.filter(({ column_name }) => column_name && changed(column_name));
  const names = words.fields.map((field) => field.column_name);
  const deleted = Object.keys({ ...before, ...after }).filter(
    (column) => PROPERTY.test(column) && !names.includes(column) && changed(column),
  );
  return [
    ...known.map((field) => {
      const column = field.column_name!;
      return propertyDifference(field, before[column], after[column], words.schemas);
    }),
    ...deleted.map((column) =>
      propertyDifference(undefined, before[column], after[column], words.schemas),
    ),
  ];
}

/** What changed in the record itself or in its properties. */
export function changedFields<Key extends string>(
  kind: RecordKind<Key>,
  event: Event,
  words: Words<Key>,
): Difference[] {
  return event.changes.flatMap((change: Change) => {
    if (change.table_name !== `${kind.name}.${kind.name}`) return [];
    const before = (change.before ?? {}) as Values;
    const after = (change.after ?? {}) as Values;
    return [
      ...ownDifferences(kind, before, after, words),
      ...columnDifferences(before, after, words),
    ];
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
      return { icon: "plus", color: "blue", verb: t.records.created, details: [] };
    case `${kind.one}.archived`:
      return { icon: "box", color: "orange", verb: t.records.archived, details: [] };
    case `${kind.one}.restored`:
      return { icon: "undo", color: "green", verb: t.records.restored, details: [] };
    case `${kind.one}.updated`: {
      const details = changedFields(kind, event, words).map(
        ({ label, text }) => `${label}${t.common.colon}${text}`,
      );
      return { icon: "pen", color: "purple", verb: t.records.updated, details };
    }
    default:
      return { icon: "pen", color: "purple", verb: t.records.otherChange, details: [] };
  }
}

/** Who did it: a person, or a program using the API. */
export function authorOf(event: Pick<Event, "actor" | "actor_name">): string {
  return actorName(event.actor, event.actor_name);
}

/** Who did what the system reacted to, if it did it. */
export function originOf(event: Pick<Event, "origin" | "origin_name">): string | null {
  return event.origin && actorName(event.origin, event.origin_name);
}

export function actorName(actor: string, name: string | null): string {
  if (name) return name;
  if (actor.startsWith("token:")) return actor.slice("token:".length);
  if (actor === "migration") return t.records.byUpdate;
  if (actor === "system" || actor.startsWith("system:")) return t.records.bySystem;
  return t.records.bySupport;
}
