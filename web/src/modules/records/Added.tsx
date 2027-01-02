/** The fields that the tenant added to a row linked to a record: an address, an e-mail… */
import { Fragment, useState } from "react";
import type { Field } from "../../api/types/Field.ts";
import { ApiError } from "../../api/error.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { ExtendedInput, SavedRow } from "../schemas/ExtendedInput.tsx";
import { Live } from "../schemas/formula/Live.tsx";
import { MaskedRow } from "../schemas/Masked.tsx";
import { Pending, usePendingIn } from "../schemas/Pending.tsx";
import { useSchemas } from "../schemas/queries.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { activeOnly, type DraftObject, draftsOf, type Values, valuesOf, valueText, withdrawnIn } from "../schemas/values.ts";
import { MarkedText, WithMark } from "../schemas/Withdrawn.tsx";
import { fieldsOf } from "./kind.ts";
import { isSingle } from "./onlyOne.ts";

/** What is typed for these fields, at the end of a form. `target`: their table. */
export function useAdded(target: string, saved: Values = {}) {
  // Already read by the page of the record.
  const schemas = useSchemas().data ?? [];
  const fields = activeOnly(fieldsOf(target, schemas));
  const [drafts, setDrafts] = useState(() => draftsOf(fields, saved, schemas));
  return {
    schemas,
    extended: () => valuesOf(fields, drafts, schemas),
    /** `record`: what is typed in the rest of the form. */
    inputs: (error: unknown, record: object) => (
      <AddedInputs
        live={{ target, record: { ...record, extended: valuesOf(fields, drafts, schemas) } }}
        fields={fields}
        drafts={drafts}
        onChange={setDrafts}
        schemas={schemas}
        error={error}
        saved={saved}
      />
    ),
  };
}

const NONE: Values = {};

/** The row as it would be sent, for what is worked out with it. */
export type Typed = Omit<Parameters<typeof Live>[0], "fields" | "children">;

export function AddedInputs({
  bare = false,
  saved = NONE,
  live,
  ...props
}: {
  /** Alone in the form: nothing to tell them from. */
  bare?: boolean;
  /** What the row has now. */
  saved?: Values | undefined;
  live: Typed;
  fields: Field[];
  drafts: DraftObject;
  onChange: (drafts: DraftObject) => void;
  schemas: ExtendedSchema[];
  /** Answer of the server. */
  error: unknown;
}) {
  // What waits for another row is not about this one.
  const inputs = (
    <MaskedRow value={null}>
      <SavedRow value={saved}>
        <Live {...live} fields={props.fields}>
          <ExtendedInput {...props} path="extended" />
        </Live>
      </SavedRow>
    </MaskedRow>
  );
  if (bare) return inputs;
  return props.fields.length > 0 && <Section>{inputs}</Section>;
}

function Section({ children }: { children: React.ReactNode }) {
  const { tenant } = useTenant();
  return (
    <section className="added stack tight">
      <h3>{t.records.fieldsOf(tenant.name)}</h3>
      {children}
    </section>
  );
}

/** Whether an answer of the server is shown under one of these fields, or of what only some rows have. */
export const isAboutAdded = (error: unknown) =>
  error instanceof ApiError && /^(extended|specializations)\./.test(error.field ?? "");

/** Whether one of them has a value withdrawn from its list since. */
export const hasWithdrawn = (target: string, values: Values, schemas: ExtendedSchema[]) =>
  fieldsOf(target, schemas).some((field) => withdrawnIn(field, values[field.key], schemas).length > 0);

/** Those that are filled, under the row. */
export function AddedLines({
  target,
  values,
  schemas,
  fields = fieldsOf(target, schemas),
  row = null,
}: {
  target: string;
  values: Values;
  schemas: ExtendedSchema[];
  /** Only these ones, in this order. */
  fields?: Field[];
  /** Its id, for its masked values to be shown on demand. */
  row?: string | null;
}) {
  const pendingFor = usePendingIn(row);
  // What a single row has is a badge: see `Badges`.
  const filled = fields.filter(
    (field) => (values[field.key] !== undefined && !isSingle(field)) || pendingFor(field),
  );
  return (
    <MaskedRow value={row}>
      {filled.map((field) => (
        <span key={field.id} className="added-line">
          <span className="muted">{named(field.labels)}</span>{" "}
          {values[field.key] === undefined ? (
            <span className="muted">{t.common.notFilled}</span>
          ) : (
            <Filled {...{ field, values, schemas }} />
          )}
          <Pending field={field} schemas={schemas} />
        </span>
      ))}
    </MaskedRow>
  );
}

function Filled({ field, values, schemas }: { field: Field; values: Values; schemas: ExtendedSchema[] }) {
  const value = values[field.key]!;
  if (field.type !== "object" || !Array.isArray(value)) {
    return (
      <span className="pre">
        <MarkedText {...{ field, value, schemas }} />
      </span>
    );
  }
  // Each one on its line, rather than how many there are.
  return (
    <span className="pre">
      {value.map((item, index) => (
        // Never reordered here, and without any identity of their own.
        // oxlint-disable-next-line react/no-array-index-key
        <Fragment key={index}>
          {index > 0 && "\n"}
          <WithMark field={field} value={item} schemas={schemas}>
            {valueText(field, item, schemas)}
          </WithMark>
        </Fragment>
      ))}
    </span>
  );
}
