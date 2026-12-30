import { useState } from "react";
import type { Field } from "../../api/types/Field.ts";
import type { ListValueDetail } from "../../api/types/ListValueDetail.ts";
import { t } from "../../i18n/index.ts";
import { problemOf } from "../../i18n/messages.ts";
import { columnNames } from "../../i18n/names.ts";
import { Button } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { ExtendedInput } from "../schemas/ExtendedInput.tsx";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { typeOptions } from "../schemas/typeLists.ts";
import { type Channel, filledRows, type ReachRow } from "./channels.ts";

/** The e-mails or the phones of a new contact. */
export function ReachInputs({
  channel,
  types,
  rows,
  create,
  onChange,
  error,
  fields,
  schemas,
}: {
  channel: Channel;
  types: ListValueDetail[];
  rows: ReachRow[];
  /** Another row, as it starts. */
  create: () => ReachRow;
  onChange: (rows: ReachRow[]) => void;
  /** Answer of the server, about the rows that are not empty. */
  error: unknown;
  /** Asked for each row, once something is typed there. */
  fields: Field[];
  schemas: ExtendedSchema[];
}) {
  const options = typeOptions(types);
  // The row just added, ready to be typed.
  const [added, setAdded] = useState<number | null>(null);
  const filled = filledRows(rows);
  const set = (row: ReachRow, change: Partial<ReachRow>) =>
    onChange(rows.map((other) => (other === row ? { ...row, ...change } : other)));
  return (
    <fieldset>
      <legend>
        {columnNames("contacts", [channel.name])[channel.name]}{" "}
        <span className="optional">{t.common.optional}</span>
      </legend>
      <ul className="stack tight">
        {rows.map((row, index) => {
          const label = index > 0 ? `${channel.texts.label} ${index + 1}` : channel.texts.label;
          const place = `${channel.name}[${filled.indexOf(row)}]`;
          const [kind, value] = [`${place}.kind`, `${place}.value`].map((f) => problemOf(error, f));
          return (
            <li key={row.id} className="lines">
              <span className="reach-row">
                <select
                  aria-label={`${t.common.type}, ${label}`}
                  aria-invalid={kind ? true : undefined}
                  value={row.kind}
                  onChange={(event) => set(row, { kind: event.target.value })}
                >
                  {options.map((option) => (
                    <option key={option.value} value={option.value}>
                      {option.label}
                    </option>
                  ))}
                </select>
                <input
                  type={channel.input}
                  aria-label={label}
                  aria-invalid={value ? true : undefined}
                  // oxlint-disable-next-line jsx-a11y/no-autofocus -- asked by the button pressed
                  autoFocus={row.id === added}
                  value={row.value}
                  onChange={(event) => set(row, { value: event.target.value })}
                />
                {rows.length > 1 && (
                  <Button
                    aria-label={t.common.removeThis(label)}
                    onClick={() => onChange(rows.filter((other) => other !== row))}
                  >
                    {t.common.remove}
                  </Button>
                )}
              </span>
              {(kind ?? value) && <span className="error">{kind ?? value}</span>}
              {fields.length > 0 && filled.includes(row) && (
                <div className="added-row stack tight">
                  <ExtendedInput
                    fields={fields}
                    drafts={row.extended}
                    onChange={(extended) => set(row, { extended })}
                    schemas={schemas}
                    error={error}
                    path={`${place}.extended`}
                  />
                </div>
              )}
            </li>
          );
        })}
      </ul>
      <div>
        <Button
          onClick={() => {
            const row = create();
            setAdded(row.id);
            onChange([...rows, row]);
          }}
        >
          <Icon name="plus" />
          {channel.texts.add}
        </Button>
      </div>
    </fieldset>
  );
}
