import type { Field } from "../../api/types/Field.ts";
import type { SchemaDetail } from "../../api/types/SchemaDetail.ts";
import { activeOnly, type DraftObject, draftsOf, valuesOf } from "../schemas/values.ts";
import { same } from "./changes.ts";
import { type AnyRecord, keysOf, type RecordKind } from "./kind.ts";

/** What is being typed in the form of a record. */
export type RecordDraft<Key extends string> = Record<Key, string> & { extended: DraftObject };

export function draftOf<Key extends string>(
  kind: RecordKind<Key>,
  record: AnyRecord,
  fields: Field[],
  schemas: SchemaDetail[],
): RecordDraft<Key> {
  const values = record as unknown as Record<Key, string | null>;
  const own = Object.fromEntries(keysOf(kind).map((key) => [key, values[key] ?? ""]));
  return {
    ...(own as Record<Key, string>),
    extended: draftsOf(fields, record.extended, schemas),
  };
}

/** What to send. An empty field is sent as nothing, unless it is required. */
export function inputOf<Key extends string>(
  kind: RecordKind<Key>,
  draft: RecordDraft<Key>,
  fields: Field[],
  schemas: SchemaDetail[],
) {
  const own = Object.fromEntries(
    keysOf(kind).map((key) => [key, draft[key] || (kind.required.includes(key) ? "" : null)]),
  );
  return { ...own, extended: valuesOf(activeOnly(fields), draft.extended, schemas) };
}

/**
 * Brings someone else's changes into what is being typed. Whatever was
 * touched here is kept; the rest takes their latest value.
 */
export function merge<Key extends string>(
  kind: RecordKind<Key>,
  base: RecordDraft<Key>,
  mine: RecordDraft<Key>,
  theirs: RecordDraft<Key>,
): RecordDraft<Key> {
  const pick = <T>(before: T, typed: T, latest: T) => (same(before, typed) ? latest : typed);
  const own = Object.fromEntries(
    keysOf(kind).map((key) => [key, pick(base[key], mine[key], theirs[key])]),
  );
  const extended = { ...theirs.extended };
  for (const key of Object.keys(mine.extended)) {
    extended[key] = pick(base.extended[key], mine.extended[key], theirs.extended[key]);
  }
  return { ...(own as unknown as Record<Key, string>), extended };
}

/** Whether a difference is about something also changed in this form. */
export function isTouched<Key extends string>(
  base: RecordDraft<Key>,
  mine: RecordDraft<Key>,
  key: string,
): boolean {
  if (key.startsWith("extended.")) {
    const property = key.slice("extended.".length);
    return !same(base.extended[property], mine.extended[property]);
  }
  return !same(base[key as Key], mine[key as Key]);
}
