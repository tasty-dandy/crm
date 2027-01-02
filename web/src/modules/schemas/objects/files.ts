/** What a field for files accepts, in the property grid. */
import type { AcceptedFiles } from "../../../api/types/AcceptedFiles.ts";
import type { Field } from "../../../api/types/Field.ts";
import type { FieldType } from "../../../api/types/FieldType.ts";
import type { Value } from "../../../property-grid/index.ts";

export type FileRules = Pick<Field, "accepts" | "max_size">;

/** In megabytes, as the server starts. */
const LARGEST = 10;

export const fileRulesOf = ({ accepts, max_size }: FileRules): FileRules => ({ accepts, max_size });

/** Those that a field of this type starts with. */
export const fileRulesFor = (type: FieldType): FileRules =>
  type === "file" ? { accepts: "any", max_size: LARGEST } : { accepts: null, max_size: null };

/** Once this property is changed. `null` when it is not about them. */
export function changedFileRules(rules: FileRules, key: string, value: Value): FileRules | null {
  if (key === "accepts") return { ...fileRulesOf(rules), accepts: value as AcceptedFiles };
  // Left empty, it is refused when it is saved.
  if (key === "max_size") {
    return { ...fileRulesOf(rules), max_size: typeof value === "number" ? value : -1 };
  }
  return null;
}

export const fileValues = ({ accepts, max_size }: FileRules): Record<string, Value> => ({
  accepts,
  max_size: max_size === -1 ? null : max_size,
});

export const sameFileRules = (one: FileRules, other: FileRules) =>
  one.accepts === other.accepts && one.max_size === other.max_size;
