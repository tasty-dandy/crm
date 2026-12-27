import type { Field } from "../../api/types/Field.ts";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import type { SchemaDetail } from "../../api/types/SchemaDetail.ts";
import { calendarDate } from "../../ui/format.ts";
import { t } from "../../i18n/index.ts";
import { choiceName, named } from "../../i18n/names.ts";
import { number } from "../../i18n/words.ts";
import { readNumber, typedNumber } from "./numbers.ts";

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

export function activeFields(schema: SchemaDetail | undefined): Field[] {
  return activeOnly(schema?.fields ?? []);
}

/** Fields of the structure a property is made of, archived ones included. */
export function nestedFields(field: Field, schemas: SchemaDetail[]): Field[] {
  return schemas.find((schema) => schema.id === field.nested_schema_id)?.fields ?? [];
}

export function draftOf(field: Field, value: JsonValue | undefined, schemas: SchemaDetail[]): Draft {
  if (field.multiple) {
    return Array.isArray(value) ? value.map((item) => draftOne(field, item, schemas)) : [];
  }
  return draftOne(field, value, schemas);
}

export function draftOne(field: Field, value: JsonValue | undefined, schemas: SchemaDetail[]): Draft {
  if (field.type === "object") {
    return draftsOf(nestedFields(field, schemas), isObject(value) ? value : {}, schemas);
  }
  if (value === undefined || value === null) return "";
  return field.type === "number" ? typedNumber(Number(value)) : String(value);
}

export function draftsOf(fields: Field[], values: Values, schemas: SchemaDetail[]): DraftObject {
  return Object.fromEntries(
    fields.map((field) => [field.key, draftOf(field, values[field.key], schemas)]),
  );
}

/** The value typed, or nothing if it was left empty. */
export function valueOf(
  field: Field,
  draft: Draft | undefined,
  schemas: SchemaDetail[],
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
  schemas: SchemaDetail[],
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
  schemas: SchemaDetail[],
): { [key: string]: JsonValue } {
  const values: { [key: string]: JsonValue } = {};
  for (const field of fields) {
    const value = valueOf(field, drafts[field.key], schemas);
    if (value !== undefined) values[field.key] = value;
  }
  return values;
}

/** A value on one line. */
export function valueText(field: Field, value: JsonValue, schemas: SchemaDetail[]): string {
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
  if (field.type === "choice") return choiceName(field.options, String(value));
  return String(value);
}
