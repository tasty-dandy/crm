import type { Field } from "../../api/types/Field.ts";
import type { LinkedRecord } from "../../api/types/LinkedRecord.ts";
import type { Norm } from "../../api/types/Norm.ts";
import type { StoredFile } from "../../api/types/StoredFile.ts";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import type { ExtendedSchema } from "./schema.ts";
import { calendarDate } from "../../ui/format.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { number } from "../../i18n/words.ts";
import type { ValueList } from "../../api/types/ValueList.ts";
import { isKeyWithdrawn, pathName } from "./valueTree.ts";
import { readNumber, typedNumber } from "./numbers.ts";
import { USER } from "./people.ts";
import { isCalculated } from "./formula/pieces.ts";

/** What is being typed for a value: text, even for a number or a date. */
export type Draft = string | Draft[] | DraftObject;
export interface DraftObject {
  [key: string]: Draft | undefined;
}
export type Values = { [key: string]: JsonValue | undefined };

export function isObject(value: JsonValue | undefined): value is { [key: string]: JsonValue } {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

export function activeOnly(fields: Field[]): Field[] {
  return fields.filter((field) => !field.archived_at);
}

export function activeFields(schema: ExtendedSchema | undefined): Field[] {
  return activeOnly(schema?.fields ?? []);
}

/** Fields of the structure a property is made of, archived ones included. */
export function nestedFields(field: Field, schemas: ExtendedSchema[]): Field[] {
  return schemas.find((schema) => schema.id === field.nested_schema_id)?.fields ?? [];
}

export function draftOf(field: Field, value: JsonValue | undefined, schemas: ExtendedSchema[]): Draft {
  if (field.multiple) {
    return Array.isArray(value) ? value.map((item) => draftOne(field, item, schemas)) : [];
  }
  return draftOne(field, value, schemas);
}

export function draftOne(field: Field, value: JsonValue | undefined, schemas: ExtendedSchema[]): Draft {
  if (field.type === "object") {
    return draftsOf(nestedFields(field, schemas), isObject(value) ? value : {}, schemas);
  }
  if (value === undefined || value === null) return "";
  return field.type === "number" ? typedNumber(Number(value)) : String(value);
}

export function draftsOf(fields: Field[], values: Values, schemas: ExtendedSchema[]): DraftObject {
  return Object.fromEntries(
    fields.map((field) => [field.key, draftOf(field, values[field.key], schemas)]),
  );
}

/** The list of a property, once it is read. */
export function listOf(field: Field, schemas: ExtendedSchema[]): ValueList | undefined {
  const schema = schemas.find(({ id }) => id === field.schema_id);
  return schema?.lists.find(({ key }) => key === field.list);
}

export function normOf(field: Field, schemas: ExtendedSchema[]): Norm | undefined {
  const schema = schemas.find(({ id }) => id === field.schema_id);
  return schema?.norms.find(({ key }) => key === field.norm);
}

export const namesOf = (field: Field, schemas: ExtendedSchema[]) =>
  schemas.find(({ id }) => id === field.schema_id)?.names;

/** The record that a link leads to: see `LinkNames.get`. */
export const linkedRecord = (field: Field, value: JsonValue, schemas: ExtendedSchema[]) =>
  namesOf(field, schemas)?.get(field.target!, String(value));

function linkText(field: Field, value: JsonValue, schemas: ExtendedSchema[]): string {
  const record = linkedRecord(field, value, schemas);
  // Someone is not archived: they left.
  if (record?.archived && field.target === USER) return t.records.accessClosed(record.name);
  return nameText(record);
}

/** The name of a record, as far as it is known: see `LinkNames.get`. */
export function nameText(record: LinkedRecord | null | undefined): string {
  if (!record) return record === null ? t.links.hidden : t.links.reading;
  return record.archived ? t.links.archived(record.name) : record.name;
}

/** What is known of a file: see `LinkNames.get`. */
export const fileOf = (field: Field, id: JsonValue, schemas: ExtendedSchema[]) =>
  schemas.find((schema) => schema.id === field.schema_id)?.files?.get("file", String(id));

/** The name of a file, and what became of it. */
export function fileText(file: StoredFile | null | undefined): string {
  if (!file) return t.links.reading;
  if (file.state === "not_copied") return t.schemas.files.notCopied;
  if (file.state !== "erased") return file.name;
  return file.name ? t.schemas.files.erasedNamed(file.name) : t.schemas.files.erased;
}

/** Name of a value of the list, even if it was withdrawn since. */
function listText(field: Field, value: string, schemas: ExtendedSchema[]): string {
  const list = listOf(field, schemas);
  const current = list?.values.find(({ key }) => key === value);
  if (list && current) return pathName(list.values, current.id);
  const former = list?.former.find(({ key }) => key === value);
  return former ? named(former.labels) : value;
}

/**
 * Names of the values that were withdrawn from their list since, wherever they are in this one.
 * None in an archived field: nobody can choose another.
 */
export function withdrawnIn(
  field: Field,
  value: Draft | JsonValue | undefined,
  schemas: ExtendedSchema[],
): string[] {
  if (value === undefined || value === null || value === "" || field.archived_at) return [];
  if (Array.isArray(value)) return value.flatMap((item) => withdrawnIn(field, item, schemas));
  if (field.type === "object" && typeof value === "object") {
    return nestedFields(field, schemas).flatMap((nested) =>
      withdrawnIn(nested, value[nested.key], schemas),
    );
  }
  if (field.type !== "list") return [];
  const list = listOf(field, schemas);
  const key = String(value);
  return list && isKeyWithdrawn(list.values, key) ? [listText(field, key, schemas)] : [];
}

/** The value typed, or nothing if it was left empty. */
export function valueOf(
  field: Field,
  draft: Draft | undefined,
  schemas: ExtendedSchema[],
): JsonValue | undefined {
  if (field.multiple) {
    if (!Array.isArray(draft) || draft.length === 0) return undefined;
    // Empty items keep their place, for errors to name the right one.
    return draft.map((item) => valueOfOne(field, item, schemas) ?? null);
  }
  return valueOfOne(field, draft, schemas);
}

function valueOfOne(
  field: Field,
  draft: Draft | undefined,
  schemas: ExtendedSchema[],
): JsonValue | undefined {
  if (field.type === "object") {
    if (typeof draft !== "object" || Array.isArray(draft)) return undefined;
    const values = valuesOf(nestedFields(field, schemas), draft, schemas);
    return Object.keys(values).length > 0 ? values : undefined;
  }
  if (typeof draft !== "string") return undefined;
  const text = draft.trim();
  if (text === "") return undefined;
  if (field.type === "boolean") return text === "true";
  if (field.type === "number") {
    // Sent as typed: the server says what is wrong.
    return readNumber(text) ?? text;
  }
  return draft;
}

export function valuesOf(
  fields: Field[],
  drafts: DraftObject,
  schemas: ExtendedSchema[],
): { [key: string]: JsonValue } {
  const values: { [key: string]: JsonValue } = {};
  for (const field of fields) {
    // Nobody types it.
    if (isCalculated(field)) continue;
    const value = valueOf(field, drafts[field.key], schemas);
    if (value !== undefined) values[field.key] = value;
  }
  return values;
}

/** A value on one line. */
export function valueText(field: Field, value: JsonValue, schemas: ExtendedSchema[]): string {
  if (Array.isArray(value)) {
    return field.type === "object"
      ? t.records.items(value.length)
      : value.map((item) => valueText(field, item, schemas)).join(", ");
  }
  if (isObject(value)) {
    return nestedFields(field, schemas)
      .flatMap((nested) => {
        const part = value[nested.key];
        return part === undefined ? [] : [named(nested.labels) + t.common.colon + valueText(nested, part, schemas)];
      })
      .join(", ");
  }
  if (typeof value === "boolean") return value ? t.common.yes : t.common.no;
  if (typeof value === "number") return number(value);
  if (field.type === "date" && typeof value === "string") return calendarDate(value);
  if (field.type === "link") return linkText(field, value, schemas);
  if (field.type === "file") return fileText(fileOf(field, value, schemas));
  if (field.type === "list") return listText(field, String(value), schemas);
  return String(value);
}
