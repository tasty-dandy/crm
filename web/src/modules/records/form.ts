import type { Field } from "../../api/types/Field.ts";
import type { Specialization } from "../../api/types/Specialization.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { activeOnly, type DraftObject, draftsOf, valuesOf } from "../schemas/values.ts";
import { same } from "./changes.ts";
import { type AnyRecord, fieldsOf, keysOf, type RecordKind } from "./kind.ts";

/** What is typed in the specializations of a record, by key. */
export type SpecializationDrafts = Record<string, DraftObject>;

/** One of an object: its key, and the name of its fields in the schemas. */
export type SpecializationOf = Pick<Specialization, "key" | "table">;

/** What is being typed in the form of a record. */
export type RecordDraft<Key extends string> = Record<Key, string> & {
  extended: DraftObject;
  specializations: SpecializationDrafts;
};

export function draftOf<Key extends string>(
  kind: RecordKind<Key>,
  record: AnyRecord,
  fields: Field[],
  schemas: ExtendedSchema[],
): RecordDraft<Key> {
  const values = record as unknown as Record<Key, string | null>;
  const own = Object.fromEntries(keysOf(kind).map((key) => [key, values[key] ?? ""]));
  return {
    ...(own as Record<Key, string>),
    extended: draftsOf(fields, record.extended, schemas),
    specializations: draftsIn(record.specializations ?? [], schemas),
  };
}

/** What a record or a row has in its specializations, as its form starts. */
export const draftsIn = (
  saved: Pick<Specialization, "key" | "table" | "extended">[],
  schemas: ExtendedSchema[],
): SpecializationDrafts =>
  Object.fromEntries(
    saved.map(({ key, table, extended }) => [
      key,
      draftsOf(fieldsOf(table, schemas), extended, schemas),
    ]),
  );

/** What to send of these specializations: those that are left out stay as they are. */
export const specializationsOf = (
  of: SpecializationOf[],
  drafts: SpecializationDrafts,
  schemas: ExtendedSchema[],
) =>
  Object.fromEntries(
    of.map(({ key, table }) => [
      key,
      valuesOf(activeOnly(fieldsOf(table, schemas)), drafts[key] ?? {}, schemas),
    ]),
  );

/** What to send. An empty field is sent as nothing, unless it is required. */
export function inputOf<Key extends string>(
  kind: RecordKind<Key>,
  draft: RecordDraft<Key>,
  fields: Field[],
  schemas: ExtendedSchema[],
  specializations: SpecializationOf[] = [],
) {
  const own = Object.fromEntries(
    keysOf(kind).map((key) => [key, draft[key] || (kind.required.includes(key) ? "" : null)]),
  );
  return {
    ...own,
    extended: valuesOf(activeOnly(fields), draft.extended, schemas),
    specializations: specializationsOf(specializations, draft.specializations, schemas),
  };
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
  const merged = (base: DraftObject = {}, mine: DraftObject = {}, theirs: DraftObject = {}) => {
    const all = { ...theirs };
    for (const key of Object.keys(mine)) all[key] = pick(base[key], mine[key], theirs[key])!;
    return all;
  };
  const keys = Object.keys({ ...theirs.specializations, ...mine.specializations });
  return {
    ...(own as unknown as Record<Key, string>),
    extended: merged(base.extended, mine.extended, theirs.extended),
    specializations: Object.fromEntries(
      keys.map((key) => [
        key,
        merged(base.specializations[key], mine.specializations[key], theirs.specializations[key]),
      ]),
    ),
  };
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
  const [specialization, name = "", property = ""] = key.split(".");
  if (specialization === "specializations") {
    return !same(base.specializations[name]?.[property], mine.specializations[name]?.[property]);
  }
  return !same(base[key as Key], mine[key as Key]);
}
