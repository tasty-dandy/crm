import type { MergeField } from "../../../api/types/MergeField.ts";
import type { MergePreview } from "../../../api/types/MergePreview.ts";
import { t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import { number } from "../../../i18n/words.ts";
import {
  type Choices,
  fieldKey,
  itemsOf,
  itemsText,
  itemText,
  keeping,
  movedText,
  recordAt,
  staying,
  taking,
} from "./given.ts";
import "./merging.css";

interface Props {
  preview: MergePreview;
  choices: Choices;
  /** Something else was chosen, and the server has not answered yet. */
  reading: boolean;
  onChange: (choices: Choices) => void;
}

/** Only what differs. The records stay in their column, whichever is kept. */
export function Comparison({ preview, choices, reading, onChange }: Props) {
  const texts = t.merging;
  const { kept, other, fields, same } = preview;
  const records = kept.id === choices.one ? [kept, other] : [other, kept];
  return (
    <section className="card stack">
      <h2>{texts.differences}</h2>
      <table className="merging">
        <thead>
          <tr>
            <th scope="col">{texts.field}</th>
            {records.map(({ id, name }) => (
              <th key={id} scope="col">
                {name}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          <tr>
            <th scope="row">
              <strong>{texts.kept}</strong>
            </th>
            {records.map(({ id, name }) => (
              <td key={id}>
                <label className="checkbox">
                  <input
                    type="radio"
                    name="kept"
                    aria-label={texts.keep(name)}
                    checked={choices.kept === id}
                    onChange={() => onChange(keeping(choices, id))}
                  />
                  {texts.thisOne}
                </label>
              </td>
            ))}
          </tr>
          {fields.map((field) => (
            <tr key={field.key}>
              <th scope="row">{named(field.labels)}</th>
              {field.values ? (
                <td colSpan={2}>
                  <Several {...{ field, choices, reading, onChange }} values={field.values} />
                </td>
              ) : (
                records.map(({ id }) => {
                  const key = fieldKey(field.key);
                  const items = itemsOf(preview, field, id);
                  const text = itemsText(items);
                  const from = choices.from[key] ?? (field.side && recordAt(preview, field.side));
                  return (
                    <td key={id}>
                      <label className="checkbox">
                        <input
                          type="radio"
                          name={key}
                          aria-label={texts.take(named(field.labels), text)}
                          checked={from === id}
                          onChange={() => onChange(taking(choices, key, id))}
                        />
                        <span className={items.length > 0 ? undefined : "muted"}>{text}</span>
                      </label>
                    </td>
                  );
                })
              )}
            </tr>
          ))}
        </tbody>
      </table>
      {fields.length === 0 && <p className="muted">{texts.noDifference}</p>}
      {same.length > 0 && (
        <details>
          <summary>{texts.same(same.length)}</summary>
          <dl className="merging-same">
            {same.map(({ key, labels, value }) => (
              <div key={key}>
                <dt>{named(labels)}</dt>
                <dd>{itemsText(value)}</dd>
              </div>
            ))}
          </dl>
        </details>
      )}
    </section>
  );
}

/** The values of both, each one once. */
function Several({
  field,
  values,
  choices,
  reading,
  onChange,
}: Omit<Props, "preview"> & { field: MergeField; values: NonNullable<MergeField["values"]> }) {
  const chosen = choices.stay[fieldKey(field.key)];
  return (
    <fieldset className="merging-several">
      <legend className="visually-hidden">{named(field.labels)}</legend>
      {values.map((value) => (
        <label key={value.key} className="checkbox">
          <input
            type="checkbox"
            checked={chosen ? chosen.includes(value.key) : value.stays}
            disabled={reading}
            onChange={() => onChange(staying(field, choices, value.key))}
          />
          {itemText(value.item)}
        </label>
      ))}
    </fieldset>
  );
}

/** What leaves the record that goes, for the one that stays. */
export function Joining({ preview: { kept, moved } }: { preview: MergePreview }) {
  const texts = t.merging;
  if (moved.length === 0) return null;
  return (
    <section className="card stack">
      <h2>{texts.joins(kept.name)}</h2>
      <table>
        <thead>
          <tr>
            <th scope="col">{texts.what}</th>
            <th scope="col">{texts.count}</th>
            <th scope="col">{texts.outcome}</th>
          </tr>
        </thead>
        <tbody>
          {moved.map((one) => (
            <tr key={named(one.labels)}>
              <th scope="row">{named(one.labels)}</th>
              <td>{number(one.moved + one.same)}</td>
              <td>{movedText(one)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}
