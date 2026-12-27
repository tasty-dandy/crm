import type { SchemaDetail } from "../../api/types/SchemaDetail.ts";

/** The schema of the custom properties of accounts, once they have some. */
export function accountSchema(schemas: SchemaDetail[]): SchemaDetail | undefined {
  return schemas.find((schema) => schema.target === "accounts" && !schema.archived_at);
}
