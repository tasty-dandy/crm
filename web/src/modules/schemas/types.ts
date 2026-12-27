import type { Field } from "../../api/types/Field.ts";
import type { FieldType } from "../../api/types/FieldType.ts";
import type { SchemaDetail } from "../../api/types/SchemaDetail.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import type { Color } from "../../ui/tiles.tsx";
import { nestedFields } from "./values.ts";

export const TYPES: Record<FieldType, { sign: string; color: Color }> = {
  text: { sign: "Aa", color: "teal" },
  number: { sign: "12", color: "blue" },
  date: { sign: "31", color: "green" },
  boolean: { sign: "✓", color: "orange" },
  choice: { sign: "A/B", color: "pink" },
  object: { sign: "{ }", color: "purple" },
};

export function typeOptions() {
  return (Object.keys(TYPES) as FieldType[]).map((type) => ({
    value: type,
    label: t.schemas.types[type],
  }));
}

export function typeText(field: Field, schemas: SchemaDetail[]): string {
  if (field.type === "object") {
    const names = nestedFields(field, schemas)
      .filter((nested) => !nested.archived_at)
      .map((nested) => named(nested.labels));
    const text = names.join(", ") || t.schemas.noField;
    return field.multiple ? t.schemas.repeatedGroup(text) : t.schemas.group(text);
  }
  const text =
    field.type === "choice"
      ? t.schemas.choices(field.options.map(({ labels }) => named(labels)).join(", "))
      : t.schemas.types[field.type];
  return field.multiple ? t.schemas.severalValues(text) : text;
}
