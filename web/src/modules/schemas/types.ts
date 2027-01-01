import type { Field } from "../../api/types/Field.ts";
import type { FieldFormat } from "../../api/types/FieldFormat.ts";
import type { FieldType } from "../../api/types/FieldType.ts";
import { t } from "../../i18n/index.ts";

const TYPES: FieldType[] = ["text", "number", "date", "boolean", "list", "link", "object"];

/** Nothing leads to an object from inside a group. `groups`: a field that exists does not become one. */
export const typeOptions = ({ links, groups }: { links: boolean; groups: boolean }) =>
  TYPES.filter((type) => (links || type !== "link") && (groups || type !== "object")).map(
    (type) => ({ value: type, label: t.schemas.types[type] }),
  );

/** Those to choose from, by type. The first one is that of a field that says nothing. */
const FORMATS: Partial<Record<FieldType, FieldFormat[]>> = {
  text: ["single_line", "multiline", "mermaid"],
};

export const firstFormat = (type: FieldType): FieldFormat | null => FORMATS[type]?.[0] ?? null;

export const formatOptions = (type: FieldType) =>
  (FORMATS[type] ?? []).map((format) => ({ value: format, label: t.schemas.formats[format] }));

/** It takes the whole width, whatever is next to it. */
export const isWide = ({ type, format }: Pick<Field, "type" | "format">) =>
  type === "object" || format === "multiline" || format === "mermaid";
