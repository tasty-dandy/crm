/** What each field of an event is given by the button that sends it. */
import { useId } from "react";
import type { ButtonValue } from "../../api/types/ButtonValue.ts";
import type { Field } from "../../api/types/Field.ts";
import type { FieldSource } from "../../api/types/FieldSource.ts";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import type { ServiceField } from "../../api/types/ServiceField.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { capital } from "../../i18n/words.ts";
import { RequiredMark } from "../../property-grid/index.ts";
import { Select } from "../../ui/controls.tsx";
import { Fixed } from "../workflows/ActionFields.tsx";
import { Composer, type Insertable } from "../workflows/Composer.tsx";
import { isBlank } from "../workflows/texts.ts";
import { firstOf, type Given, type Mode, modesFor } from "./given.ts";
import "./buttons.css";

/** As what is always the same is typed for the services. */
const typedAs = ({ key, labels, type, multiple, required, list }: Field): ServiceField => ({
  key,
  labels,
  type: type === "link" ? "record" : type === "object" ? "group" : type,
  multiple,
  required,
  norm: null,
  list,
  choices: [],
  object: null,
  fields: [],
  file: null,
});

export function EventValues({
  fields,
  values,
  sources,
  insertables,
  readOnly,
  problem,
  onChange,
}: {
  /** Of the event. */
  fields: Field[];
  values: Given;
  /** What they can be copied from. */
  sources: FieldSource[];
  /** What a text can show. */
  insertables: Insertable[];
  readOnly: boolean;
  /** Why the server refuses a value, or a part of it: « title.text[1] ». */
  problem: (path: string) => string | null;
  onChange: (values: Given) => void;
}) {
  const texts = t.buttons;
  const title = useId();
  const set = (key: string, given: ButtonValue | null) => {
    const { [key]: _, ...others } = values;
    onChange(given ? { ...others, [key]: given } : others);
  };
  return (
    <section className="card stack" aria-labelledby={title}>
      <h2 id={title}>{texts.values}</h2>
      <p className="muted">{fields.length > 0 ? texts.valuesHelp : texts.noFields}</p>
      {fields.length > 0 && (
        <fieldset disabled={readOnly} className="button-values">
          {fields.map((field) => (
            <Value
              key={field.key}
              field={field}
              given={values[field.key]}
              sources={sources.filter(({ suits }) => suits.includes(field.key))}
              insertables={insertables}
              readOnly={readOnly}
              problem={(part) => problem(field.key + part)}
              onChange={(given) => set(field.key, given)}
            />
          ))}
        </fieldset>
      )}
    </section>
  );
}

function Value({
  field,
  given,
  sources,
  insertables,
  readOnly,
  problem,
  onChange,
}: {
  field: Field;
  given: ButtonValue | undefined;
  /** Only those that suit it. */
  sources: FieldSource[];
  insertables: Insertable[];
  readOnly: boolean;
  problem: (part: string) => string | null;
  onChange: (given: ButtonValue | null) => void;
}) {
  const texts = t.buttons;
  const name = named(field.labels);
  const mode: Mode = given?.mode ?? (field.required ? "ask" : "empty");
  const known = given?.mode !== "copy" || sources.some(({ key }) => key === given.source);
  return (
    <fieldset className={`workflow-fill ${mode === "text" ? "wide" : ""}`} aria-label={name}>
      <strong>
        {name}
        {field.required && (
          <>
            <RequiredMark filled={mode !== "empty"} title={t.common.required} />
            <span className="visually-hidden"> {t.common.required}</span>
          </>
        )}
      </strong>
      <Select
        label={t.workflows.comesFrom}
        value={mode}
        error={mode === "empty" || mode === "ask" ? problem("") : null}
        options={modesFor(field, sources, mode).map((mode) => ({
          value: mode,
          label: texts.modes[mode],
        }))}
        onChange={(mode) => onChange(firstOf(mode as Mode, sources))}
      />
      <div className="stack tight">
        {mode === "ask" && <p className="muted">{texts.askedThen}</p>}
        {mode === "empty" && !field.required && <p className="muted">{texts.leftEmpty}</p>}
        {given?.mode === "constant" && (
          <Fixed
            field={typedAs(field)}
            value={given.value as JsonValue}
            problem={problem("")}
            onChange={(value) => onChange({ mode: "constant", value })}
          />
        )}
        {given?.mode === "copy" && (
          <Select
            label={t.workflows.copiedFrom}
            value={given.source}
            error={problem("")}
            options={[
              ...(known ? [] : [{ value: given.source, label: t.workflows.notThere }]),
              ...sources.map(({ key, from, labels }) => ({
                value: key,
                label: named(labels),
                group: capital(named(from)),
              })),
            ]}
            onChange={(source) => onChange({ mode: "copy", source })}
          />
        )}
        {given?.mode === "text" && (
          <Composer
            label={t.workflows.texts.text}
            parts={given.text}
            insertables={insertables}
            readOnly={readOnly}
            problem={(part) =>
              problem(`.text${part}`) ??
              (part ? null : (problem("") ?? (field.required && isBlank(given.text) ? t.reasons.required : null)))
            }
            onChange={(text) => onChange({ mode: "text", text })}
          />
        )}
      </div>
    </fieldset>
  );
}
