import type { Norm } from "../../api/types/Norm.ts";
import type { SchemaDetail } from "../../api/types/SchemaDetail.ts";
import type { StoredFile } from "../../api/types/StoredFile.ts";
import type { ValueList } from "../../api/types/ValueList.ts";
import type { LinkNames } from "./linkNames.ts";

/** A schema with the lists and the norms that its fields use. */
export interface ExtendedSchema extends SchemaDetail {
  lists: ValueList[];
  norms: Norm[];
  /** Of the records that its fields lead to, if some do. */
  names?: LinkNames;
  /** Those of its fields, if some have any. */
  files?: LinkNames<StoredFile>;
}

export const extendedSchema = (
  schema: SchemaDetail,
  lists: ValueList[],
  norms: Norm[],
): ExtendedSchema => ({
  ...schema,
  lists: lists.filter(({ key }) => schema.fields.some((field) => field.list === key)),
  norms: norms.filter(({ key }) => schema.fields.some((field) => field.norm === key)),
});
