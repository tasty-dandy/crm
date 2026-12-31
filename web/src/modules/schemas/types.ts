import type { FieldType } from "../../api/types/FieldType.ts";
import { t } from "../../i18n/index.ts";

const TYPES: FieldType[] = ["text", "number", "date", "boolean", "list", "link", "object"];

/** Nothing leads to an object from inside a group. `groups`: a field that exists does not become one. */
export const typeOptions = ({ links, groups }: { links: boolean; groups: boolean }) =>
  TYPES.filter((type) => (links || type !== "link") && (groups || type !== "object")).map(
    (type) => ({ value: type, label: t.schemas.types[type] }),
  );
