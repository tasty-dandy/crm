import type { Field } from "../../api/types/Field.ts";
import type { LinkedTable } from "../../api/types/LinkedTable.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { same } from "../records/changes.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { activeOnly, valueText } from "../schemas/values.ts";
import type { OwnDetail } from "./kind.ts";

/** What the module says of a record, where the record says something else. */
export function ofModule(
  { name, extended, delivered }: Pick<OwnDetail, "name" | "extended" | "delivered">,
  fields: Field[],
  schemas: ExtendedSchema[],
  linked: LinkedTable[] = [],
): { key: string; label: string; text: string }[] {
  if (!delivered?.changed) return [];
  const its = activeOnly(fields)
    .filter(({ key }) => !same(extended[key] ?? null, delivered.extended[key] ?? null))
    .map((field) => {
      const value = delivered.extended[field.key] ?? null;
      return {
        key: field.key,
        label: named(field.labels),
        text: value === null ? t.common.notFilled : valueText(field, value, schemas),
      };
    });
  const tables = linked.filter(({ key }) => delivered.changed_tables.includes(key));
  its.push(
    ...tables.map(({ table, labels }) => ({
      key: table,
      label: named(labels),
      text: t.linked.otherRows,
    })),
  );
  return name === delivered.name
    ? its
    : [{ key: "", label: t.common.name, text: delivered.name }, ...its];
}
