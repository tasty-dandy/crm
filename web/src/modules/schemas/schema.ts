import type { SchemaDetail } from "../../api/types/SchemaDetail.ts";
import type { ValueList } from "../../api/types/ValueList.ts";

/** A schema with the lists that its fields use. */
export interface ExtendedSchema extends SchemaDetail {
  lists: ValueList[];
}

export const withLists = (schema: SchemaDetail, lists: ValueList[]): ExtendedSchema => ({
  ...schema,
  lists: lists.filter(({ key }) => schema.fields.some((field) => field.list === key)),
});
