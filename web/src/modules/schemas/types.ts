import type { FieldType } from "../../api/types/FieldType.ts";
import { t } from "../../i18n/index.ts";

const TYPES: FieldType[] = ["text", "number", "date", "boolean", "list", "object"];

/** Only the fields of the modules of the tenant lead to objects. */
export const typeOptions = (links: boolean) =>
  (links ? [...TYPES, "link" as const] : TYPES).map((type) => ({ value: type, label: t.schemas.types[type] }));
