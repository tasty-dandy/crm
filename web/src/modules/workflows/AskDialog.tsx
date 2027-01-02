/** What a button of a step asks for before the record goes on: fields of this record. */
import { useRef, useState } from "react";
import type { FollowedButton } from "../../api/types/FollowedButton.ts";
import type { ServiceField } from "../../api/types/ServiceField.ts";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import { nameToChoose } from "../../core/Absence.tsx";
import { useMembers } from "../../core/queries.ts";
import { t } from "../../i18n/index.ts";
import { problemOf } from "../../i18n/messages.ts";
import { named } from "../../i18n/names.ts";
import { Button, Dialog, ErrorNote, Select } from "../../ui/controls.tsx";
import { propertiesOf, type RecordKind } from "../records/kind.ts";
import { useFocusOnRefusal } from "../records/Refusal.tsx";
import { ExtendedInput } from "../schemas/ExtendedInput.tsx";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { OneValue } from "./ActionFields.tsx";
import { type Answers, answersOf, firstAnswers, propertyOf } from "./asking.ts";

export function AskDialog({
  kind,
  schemas,
  button,
  name,
  question,
  error,
  busy,
  onGo,
  onClose,
}: {
  kind: RecordKind<string>;
  schemas: ExtendedSchema[];
  button: FollowedButton;
  name: string;
  question: string | null;
  error: unknown;
  busy: boolean;
  onGo: (values: { [key: string]: JsonValue }) => void;
  onClose: () => void;
}) {
  const properties = propertiesOf(kind, schemas);
  const { asks } = button;
  const [answers, setAnswers] = useState(() => firstAnswers(button, properties, schemas));
  const form = useRef<HTMLFormElement>(null);
  useFocusOnRefusal(error, form);
  // Told next to the field to blame.
  const placed = asks.some(({ key }) => problemOf(error, key));
  const set = (more: Partial<Answers>) => setAnswers((now) => ({ ...now, ...more }));
  return (
    <Dialog title={name} onClose={onClose}>
      <form
        ref={form}
        noValidate
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          if (!busy) onGo(answersOf(asks, answers, properties, schemas));
        }}
      >
        {question && <p>{question}</p>}
        {asks.map((field) => {
          const property = propertyOf(field, properties);
          return property ? (
            <ExtendedInput
              key={field.key}
              fields={[property]}
              drafts={answers.drafts}
              onChange={(drafts) => set({ drafts: { ...answers.drafts, ...drafts } })}
              schemas={schemas}
              error={error}
              path="extended"
            />
          ) : (
            <Own
              key={field.key}
              field={field}
              value={answers.own[field.key] ?? null}
              problem={problemOf(error, field.key)}
              onChange={(value) => set({ own: { ...answers.own, [field.key]: value } })}
            />
          );
        })}
        {!placed && <ErrorNote error={error} />}
        <div className="row">
          <Button type="submit" primary busy={busy}>
            {named(button.labels)}
          </Button>
          <Button onClick={onClose}>{t.common.cancel}</Button>
        </div>
      </form>
    </Dialog>
  );
}

interface OwnProps {
  field: ServiceField;
  value: JsonValue;
  problem: string | null;
  onChange: (value: JsonValue) => void;
}

/** A field that the CRM gave to this type of record, rather than the company. */
function Own(props: OwnProps) {
  const { field } = props;
  const label = `${named(field.labels)}${field.required ? "" : ` ${t.common.optional}`}`;
  return field.type === "member" ? (
    <Member {...props} label={label} />
  ) : (
    <OneValue {...props} label={label} />
  );
}

function Member({ label, value, problem, onChange }: OwnProps & { label: string }) {
  const members = useMembers().data ?? [];
  const offered = members.filter(({ id, active }) => active || id === value);
  return (
    <Select
      label={label}
      value={String(value ?? "")}
      error={problem}
      options={[
        { value: "", label: t.records.noOwner },
        ...offered.map((one) => ({ value: one.id, label: nameToChoose(one) })),
      ]}
      onChange={(id) => onChange(id || null)}
    />
  );
}
