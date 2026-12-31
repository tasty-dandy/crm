import type { Field } from "../../api/types/Field.ts";
import { t } from "../../i18n/index.ts";
import { textOf } from "../../i18n/messages.ts";
import type { ExtendedSchema } from "./schema.ts";
import { normOf } from "./values.ts";

/** What the field asks of its values, before anything is refused. */
export function expected(field: Field, schemas: ExtendedSchema[]): string | null {
  const norm = normOf(field, schemas);
  if (norm) return t.norms.exampleIs(norm.example);
  const { type, minimum, maximum } = field;
  if (minimum === null && maximum === null) return null;
  return type === "number"
    ? textOf({
        reason: "number_out_of_range",
        min: minimum as number | null,
        max: maximum as number | null,
      })
    : textOf({
        reason: "date_out_of_range",
        min: minimum as string | null,
        max: maximum as string | null,
      });
}
