/** What a single row of each record has: the billing address of an account. */
import type { Field } from "../../api/types/Field.ts";
import type { Specialization } from "../../api/types/Specialization.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { activeOnly, draftsOf, type Values, valuesOf } from "../schemas/values.ts";
import { fieldsOf } from "./kind.ts";

/** What is there of a row. */
export interface RowValues {
  extended: Values;
  specializations: Specialization[];
}

/** One of these fields, in a row. */
export interface Single {
  /** As the server names it when the row goes away. */
  name: string;
  field: Field;
  /** The specialization of the row that has it. None for a field of the table itself. */
  within: Specialization | null;
  ticked: boolean;
}

/** Whether a single row has it. Once it is archived, nobody looks after it. */
export const isSingle = (field: Field) => field.only_one && !field.archived_at;

/** Those of a row, ticked or not. `target`: its table. */
export function singlesOf(target: string, schemas: ExtendedSchema[], row: RowValues): Single[] {
  const among = (table: string, within: Specialization | null, values: Values) =>
    fieldsOf(table, schemas)
      .filter(isSingle)
      .map((field) => ({
        name: within ? `${within.key}.${field.key}` : field.key,
        field,
        within,
        ticked: values[field.key] === true,
      }));
  return [
    ...among(target, null, row.extended),
    ...row.specializations
      .filter(({ active }) => active)
      .flatMap((one) => among(one.table, one, one.extended)),
  ];
}

/** What to send of a row for it to have one more, the rest as it is. */
export function withTick(
  target: string,
  schemas: ExtendedSchema[],
  row: RowValues,
  { field, within }: Single,
) {
  const sent = (table: string, values: Values) => {
    const fields = activeOnly(fieldsOf(table, schemas));
    return valuesOf(fields, draftsOf(fields, values, schemas), schemas);
  };
  const extended = sent(target, row.extended);
  const ticked = { [field.key]: true };
  // Those that are left out stay as they are.
  if (!within) return { extended: { ...extended, ...ticked }, specializations: {} };
  const inside = { ...sent(within.table, within.extended), ...ticked };
  return { extended, specializations: { [within.key]: inside } };
}

/** What the removal of a row leaves to another one, with the rows that can take it. */
export function leftBy<Row extends RowValues>(
  target: string,
  schemas: ExtendedSchema[],
  row: RowValues,
  others: Row[],
): { name: string; field: Field; rows: Row[] }[] {
  return singlesOf(target, schemas, row)
    .filter(({ ticked, field }) => ticked && field.always_one)
    .map(({ name, field, within }) => ({
      name,
      field,
      rows: others.filter(
        ({ specializations }) =>
          !within || specializations.some(({ key, row }) => key === within.key && row !== null),
      ),
    }))
    .filter(({ rows }) => rows.length > 0);
}
