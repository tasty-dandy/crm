/** What the list of an object that the tenant made tells of each record, after its name. */
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import type { Field } from "../../api/types/Field.ts";
import { propertiesOf } from "../records/kind.ts";
import type { OwnKind } from "./kind.ts";

/** Those of any record, as the server calls them: see `LISTED`. */
export const OWNER = "record.assigned_user_id";
export const CREATED = "record.created_at";
export const UPDATED = "record.updated_at";

export interface ListColumn {
  /** As the settings of a page have it. */
  key: string;
  label: string;
  /** The property that it is. */
  field?: Field;
}

/** All of them, in their usual order, the properties that were archived included. */
export const columnsOf = (kind: OwnKind, schemas: ExtendedSchema[]): ListColumn[] => [
  ...propertiesOf(kind, schemas).map((field) => ({
    key: field.key,
    label: named(field.labels),
    field,
  })),
  { key: OWNER, label: kind.labels.assigned_user_id },
  { key: CREATED, label: t.own.createdAt },
  { key: UPDATED, label: t.own.updatedAt },
];

/** Those to show: the chosen ones in their order, all of them otherwise. None is archived. */
export function shownOf(all: ListColumn[], chosen: string[] | undefined): ListColumn[] {
  const active = all.filter(({ field }) => !field?.archived_at);
  if (!chosen) return active;
  return chosen.flatMap((key) => active.find((column) => column.key === key) ?? []);
}
