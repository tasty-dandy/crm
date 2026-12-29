import type { FieldType } from "../../api/types/FieldType.ts";
import { t } from "../../i18n/index.ts";

const TYPES: FieldType[] = ["text", "number", "date", "boolean", "choice", "object"];

export const typeOptions = () =>
  TYPES.map((type) => ({ value: type, label: t.schemas.types[type] }));
