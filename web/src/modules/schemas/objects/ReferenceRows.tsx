/** The rows that a record brings with it, in one of the tables linked to its object. */
import { useRef } from "react";
import { ApiError } from "../../../api/error.ts";
import type { Field } from "../../../api/types/Field.ts";
import type { ReferenceRow } from "../../../api/types/ReferenceRow.ts";
import { t } from "../../../i18n/index.ts";
import { Button } from "../../../ui/controls.tsx";
import { rowText } from "../../records/changes.ts";
import { ExtendedInput } from "../ExtendedInput.tsx";
import type { ExtendedSchema } from "../schema.ts";
import { type DraftObject, draftsOf, valuesOf } from "../values.ts";

export interface DraftRow {
  /** None for a new one. */
  id: string | null;
  /** To tell it from the others while it is typed. */
  key: string;
  extended: DraftObject;
}

export const rowsDraft = (
  rows: ReferenceRow[],
  fields: Field[],
  schemas: ExtendedSchema[],
): DraftRow[] =>
  rows.map(({ id, extended }) => ({ id, key: id, extended: draftsOf(fields, extended, schemas) }));

/** Whether an answer of the server is shown under a field of a row. */
export const isInRow = (error: unknown) =>
  error instanceof ApiError && /^linked\.\w+\[\d+\]\.extended\./.test(error.field ?? "");

export function ReferenceRows({
  id,
  name,
  fields,
  schemas,
  rows,
  onChange,
  error,
  path,
}: {
  id: string;
  /** Of the table. */
  name: string;
  fields: Field[];
  schemas: ExtendedSchema[];
  rows: DraftRow[];
  /** None when nothing can be changed. */
  onChange?: (rows: DraftRow[]) => void;
  error: unknown;
  path: string;
}) {
  const texts = t.linked;
  const made = useRef(0);
  const textOf = ({ extended }: DraftRow) =>
    rowText(fields, valuesOf(fields, extended, schemas), schemas);
  if (!onChange) {
    return (
      <ul id={id} className="objects-several">
        {rows.map((row) => (
          <li key={row.key}>{textOf(row)}</li>
        ))}
      </ul>
    );
  }
  if (fields.length === 0) return <p id={id}>{texts.noField}</p>;
  return (
    <div id={id} className="objects-rows">
      {rows.map((row, index) => (
        <fieldset key={row.key}>
          <legend>{texts.row(index + 1)}</legend>
          <ExtendedInput
            fields={fields}
            drafts={row.extended}
            onChange={(extended) =>
              onChange(rows.map((one) => (one === row ? { ...row, extended } : one)))
            }
            schemas={schemas}
            error={error}
            path={`${path}[${index}].extended`}
          />
          <Button
            aria-label={texts.removeThis(textOf(row))}
            onClick={() => onChange(rows.filter((one) => one !== row))}
          >
            {t.common.remove}
          </Button>
        </fieldset>
      ))}
      <Button
        aria-label={texts.adding(name)}
        onClick={() =>
          onChange([
            ...rows,
            { id: null, key: `new ${made.current++}`, extended: draftsOf(fields, {}, schemas) },
          ])
        }
      >
        {texts.add}
      </Button>
    </div>
  );
}
