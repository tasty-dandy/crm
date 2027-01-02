import { useState } from "react";
import type { ListValueDetail } from "../../api/types/ListValueDetail.ts";
import { t } from "../../i18n/index.ts";
import { problemOf } from "../../i18n/messages.ts";
import { columnNames } from "../../i18n/names.ts";
import { Button } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { PresetChoice } from "../presets/useStart.tsx";
import { ExtendedInput } from "../schemas/ExtendedInput.tsx";
import { RowSpecializationParts, useSpecializations } from "../records/specializations.tsx";
import type { SpecializationDrafts } from "../records/form.ts";
import { typeOptions } from "../schemas/typeLists.ts";
import {
  askedIn,
  type Channel,
  filledRows,
  newRow,
  reachOf,
  type ReachRow,
  type RowKind,
  withPreset,
} from "./channels.ts";

/** The e-mails or the phones of a new contact. */
export function ReachInputs({
  channel,
  types,
  rows,
  of,
  onChange,
  error,
  contact,
}: {
  channel: Channel;
  types: ListValueDetail[];
  rows: ReachRow[];
  /** What they start with. */
  of: RowKind;
  onChange: (rows: ReachRow[]) => void;
  /** Answer of the server, about the rows that are not empty. */
  error: unknown;
  /** The one being typed, as it would be sent. */
  contact: object;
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
          // Once something is typed there.
          const fields = filled.includes(row) ? askedIn(of, row) : [];
          return (
            <li key={row.id} className="stack tight">
              <PresetChoice
                presets={of.presets}
                chosen={row.preset}
                onChoose={(preset) => set(row, withPreset(of, row, preset))}
                label={`${t.presets.one} · ${label}`}
              />
              <div className="lines">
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
                {fields.length > 0 && (
                  <div className="added-row stack tight">
                    <ExtendedInput
                      fields={fields}
                      drafts={row.extended}
                      onChange={(extended) => set(row, { extended })}
                      schemas={of.schemas}
                      error={error}
                      path={`${place}.extended`}
                    />
                  </div>
                )}
                {filled.includes(row) && (
                  <OnlySome
                    {...{ channel, row, of, contact, error, place }}
                    onChange={(specializations) => set(row, { specializations })}
                  />
                )}
              </div>
            </li>
          );
        })}
      </ul>
      <div>
        <Button
          onClick={() => {
            const row = newRow(of);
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

/** What only some of them have: what it requires, or what another contact had. */
function OnlySome({
  channel: { table },
  row,
  of,
  contact,
  error,
  place,
  onChange,
}: {
  channel: Channel;
  row: ReachRow;
  of: RowKind;
  contact: object;
  error: unknown;
  /** Of the row, among what is sent. */
  place: string;
  onChange: (drafts: SpecializationDrafts) => void;
}) {
  const its = useSpecializations({
    target: table,
    schemas: of.schemas,
    record: { ...reachOf(row, of), record: contact },
    drafts: row.specializations,
    onChange,
    inRow: true,
    isAsked: (key, field) => field.required || row.specializations[key]?.[field.key] !== undefined,
    at: `${place}.`,
  });
  return <RowSpecializationParts of={its} refused={error} />;
}
