/** The calculated fields of a form: they follow what is typed, and nobody types them. */
import { createContext, type ReactNode, useContext, useId } from "react";
import type { Field } from "../../../api/types/Field.ts";
import type { JsonValue } from "../../../api/types/serde_json/JsonValue.ts";
import { t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import type { ExtendedSchema } from "../schema.ts";
import { type Draft, type Values, valueOf, valueText } from "../values.ts";
import { isCalculated, isGiven } from "./pieces.ts";
import { useResults } from "./queries.ts";

const Results = createContext<Values>({});

/** What is not a field of the record, in what is sent. */
const NOT_FIELDS = new Set(["id", "extended", "specializations", "record"]);

interface LiveProps {
  /** Name of their table in the schemas. */
  target: string;
  fields: Field[];
  /** The record or the row as it would be sent, with its id if it is saved already. */
  record: object;
  /** The record that the row belongs to. */
  of?: string | undefined;
  children: ReactNode;
}

/** Around the inputs. The server tells the results, and works them out again when it saves. */
export function Live({ target, fields, record, of, children }: LiveProps) {
  const { id, extended = {}, ...own } = record as { id?: string; extended?: Values };
  const typed = fields.filter((field) => !field.archived_at && !isGiven(field));
  const values = {
    ...Object.fromEntries(Object.entries(own).filter(([key]) => !NOT_FIELDS.has(key))),
    // What was emptied is told too.
    ...Object.fromEntries(typed.map(({ key }) => [`extended.${key}`, extended[key] ?? null])),
  };
  const some = fields.some((field) => !field.archived_at && isCalculated(field));
  const { data } = useResults(target, { id: id ?? null, record: of ?? null, values }, some);
  return <Results value={(data?.extended as Values | undefined) ?? NONE}>{children}</Results>;
}

const NONE: Values = {};

/** In place of an input. `draft`: what the record has. */
export function CalculatedField({
  field,
  draft,
  schemas,
}: {
  field: Field;
  draft: Draft | undefined;
  schemas: ExtendedSchema[];
}) {
  const id = useId();
  const results = useContext(Results);
  const told = results[field.key];
  const value: JsonValue = told === undefined ? (valueOf(field, draft, schemas) ?? null) : told;
  return (
    <div className="field">
      <span id={id} className="label">
        {named(field.labels)} <CalculatedMark />
      </span>
      <output aria-labelledby={id} className="calculated-value">
        {value === null ? <span className="muted">{t.formulas.nothing}</span> : valueText(field, value, schemas)}
      </output>
      <span className="help">{t.formulas.notByHand}</span>
    </div>
  );
}

/** The same for a number that the CRM gives, once it is saved. */
export function NumberField({ field, draft }: { field: Field; draft: Draft | undefined }) {
  const id = useId();
  const has = typeof draft === "string" && draft !== "";
  return (
    <div className="field">
      <span id={id} className="label">
        {named(field.labels)}
      </span>
      <output aria-labelledby={id} className={has ? "calculated-value" : "muted"}>
        {has ? draft : t.numbers.later}
      </output>
      {has && <span className="help">{t.numbers.given}</span>}
    </div>
  );
}

export const CalculatedMark = () => <span className="chip calculated">{t.formulas.calculated}</span>;
