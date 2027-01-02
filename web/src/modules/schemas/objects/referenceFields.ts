/** The fields of an object as properties of the grid. */
import type { Field } from "../../../api/types/Field.ts";
import { t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import type { Property, Value } from "../../../property-grid/index.ts";
import { expected } from "../expected.ts";
import { readNumber, typedNumber } from "../numbers.ts";
import type { ExtendedSchema } from "../schema.ts";
import { type Draft, listOf, withdrawnIn } from "../values.ts";
import { keyOptions } from "../valueTree.ts";

/** Before their keys, in the words of the server. */
export const EXTENDED = "extended.";

const isSimple = ({ type, multiple }: Field) => !multiple && !["object", "link", "file"].includes(type);

/** `null` for what does not hold in a single input: several values, a group or a link. */
export function propertyOf(
  field: Field,
  draft: Draft | undefined,
  schemas: ExtendedSchema[],
): Property | null {
  if (!isSimple(field)) return null;
  const help = expected(field, schemas);
  const entered = {
    key: EXTENDED + field.key,
    label: named(field.labels),
    group: "fields",
    required: field.required,
    ...(help && { help }),
  };
  switch (field.type) {
    case "number":
    case "date":
    case "boolean":
      return { ...entered, type: field.type };
    case "list": {
      const values = listOf(field, schemas)?.values ?? [];
      return {
        ...entered,
        type: "choice",
        choices: keyOptions(values, typeof draft === "string" ? draft : null),
        ...(values.length === 0 && { help: t.schemas.emptyList }),
        ...(typeof draft === "string" &&
          withdrawnIn(field, draft, schemas).length > 0 && { help: t.records.notOffered }),
      };
    }
    default:
      return { ...entered, type: "text", multiline: true };
  }
}

/** What the grid shows of what is being typed. */
export function valueIn(field: Field, draft: Draft | undefined): Value {
  if (!isSimple(field) || typeof draft !== "string" || draft === "") return null;
  if (field.type === "number") return readNumber(draft);
  return field.type === "boolean" ? draft === "true" : draft;
}

/** The other way round. */
export const typedAs = (value: Value): string =>
  value === null ? "" : typeof value === "number" ? typedNumber(value) : String(value);
