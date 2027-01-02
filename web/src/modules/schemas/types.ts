import type { Field } from "../../api/types/Field.ts";
import type { FieldFormat } from "../../api/types/FieldFormat.ts";
import type { FieldType } from "../../api/types/FieldType.ts";

/** Those to choose from, by type. The first one is that of a field that says nothing. */
const FORMATS: Partial<Record<FieldType, FieldFormat[]>> = {
  text: ["single_line", "multiline", "mermaid"],
};

export const firstFormat = (type: FieldType): FieldFormat | null => FORMATS[type]?.[0] ?? null;

/** It takes the whole width, whatever is next to it. */
export const isWide = ({ type, format }: Pick<Field, "type" | "format">) =>
  type === "object" || type === "file" || format === "multiline" || format === "mermaid";
