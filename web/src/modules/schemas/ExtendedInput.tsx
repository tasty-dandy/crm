import { createContext, useContext, useState } from "react";
import type { Field } from "../../api/types/Field.ts";
import type { ExtendedSchema } from "./schema.ts";
import { Button, Labeled, Select, TextInput } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { DiagramPreview } from "./diagrams/Diagram.tsx";
import { expected } from "./expected.ts";
import { FilesInput } from "./files/FilesInput.tsx";
import { CalculatedField, NumberField } from "./formula/Live.tsx";
import { isCalculated } from "./formula/pieces.ts";
import { LinkInput, LinksInput } from "./LinkInput.tsx";
import { MaskedRow } from "./Masked.tsx";
import { isMask, MaskedInput } from "./MaskedInput.tsx";
import { PeopleInput, peopleHelp } from "./People.tsx";
import { leadsToPeople } from "./people.ts";
import { usePendingIn } from "./Pending.tsx";
import { type Draft, type DraftObject, draftOne, listOf, nestedFields, valueText, type Values, withdrawnIn } from "./values.ts";
import { keyOptions } from "./valueTree.ts";
import { t } from "../../i18n/index.ts";
import { problemOf } from "../../i18n/messages.ts";
import { named } from "../../i18n/names.ts";

/** What the row being changed has now. What one row always has is not taken away from it. */
export const SavedRow = createContext<Values>({});

interface Common {
  schemas: ExtendedSchema[];
  /** Last answer of the server, shown next to the value to blame. */
  error: unknown;
}

interface FieldsProps extends Common {
  fields: Field[];
  drafts: DraftObject;
  onChange: (drafts: DraftObject) => void;
  /** Where these values are, in the words of the server. */
  path: string;
  help?: string;
}

/** Inputs for the active properties of a schema. */
export function ExtendedInput({ fields, drafts, onChange, path, ...common }: FieldsProps) {
  return fields
    .filter((field) => !field.archived_at)
    .map((field) => (
      <Property
        key={field.id}
        {...common}
        field={field}
        draft={drafts[field.key]}
        onChange={(draft) => onChange({ ...drafts, [field.key]: draft })}
        path={`${path}.${field.key}`}
      />
    ));
}

interface PropertyProps extends Common {
  field: Field;
  draft: Draft | undefined;
  onChange: (draft: Draft) => void;
  path: string;
  help?: string;
}

function Property({ field: whole, draft, onChange, path, ...common }: PropertyProps) {
  const pending = usePendingIn(useContext(MaskedRow))(whole);
  // Its value is on its way: it can stay empty until then.
  const field = pending ? { ...whole, required: false } : whole;
  const problem = problemOf(common.error, path);
  if (isCalculated(field)) return <CalculatedField {...{ field, draft }} schemas={common.schemas} />;
  if (field.numbering) return <NumberField {...{ field, draft }} />;
  if (field.type === "file") {
    const { schemas } = common;
    return (
      <FilesInput
        {...{ field, draft, onChange, schemas }}
        problem={chosenIn({ draft, path, error: common.error }).problem ?? null}
        help={pending && t.schemas.approvals.alreadyAsked}
      />
    );
  }
  if (!field.multiple) {
    if (field.type !== "object") {
      return (
        <Simple
          {...common}
          {...(pending && { help: t.schemas.approvals.alreadyAsked })}
          field={field}
          label={named(field.labels)}
          draft={draft}
          onChange={onChange}
          path={path}
        />
      );
    }
    return (
      <Group field={field} problem={problem}>
        <div className="group">
          <Structure {...common} field={field} draft={draft} onChange={onChange} path={path} />
        </div>
      </Group>
    );
  }

  if (field.type === "list") {
    return <Several {...common} field={field} draft={draft} onChange={onChange} path={path} />;
  }
  if (field.type === "link" && leadsToPeople(field)) {
    return <People {...common} field={field} draft={draft} onChange={onChange} path={path} />;
  }
  if (field.type === "link") {
    return <Records {...common} field={field} draft={draft} onChange={onChange} path={path} />;
  }
  const items = Array.isArray(draft) ? draft : [];
  const replace = (index: number, item: Draft) =>
    onChange(items.map((current, i) => (i === index ? item : current)));
  return (
    <Group field={field} problem={problem}>
      {items.map((item, index) => {
        const props = {
          ...common,
          field,
          draft: item,
          onChange: (changed: Draft) => replace(index, changed),
          path: `${path}[${index}]`,
        };
        return (
          // Items have no identity of their own, and every input is controlled.
          // oxlint-disable-next-line react/no-array-index-key
          <div key={index} className={field.type === "object" ? "group" : "group plain"}>
            {field.type === "object" ? (
              <Structure {...props} />
            ) : (
              <Simple {...props} label={`${named(field.labels)} ${index + 1}`} />
            )}
            <Button
              aria-label={t.common.removeThis(`${named(field.labels)} ${index + 1}`)}
              onClick={() => onChange(items.filter((_, i) => i !== index))}
            >
              {t.common.remove}
            </Button>
          </div>
        );
      })}
      <div>
        <Button
          aria-label={t.schemas.addTo(named(field.labels))}
          onClick={() => onChange([...items, draftOne(field, undefined, common.schemas)])}
        >
          <Icon name="plus" />
          {field.type === "object" ? t.schemas.addRow : t.schemas.addValue}
        </Button>
      </div>
    </Group>
  );
}

/** The values chosen, and what is wrong with one of them or with all. */
function chosenIn({ draft, path, error }: Pick<PropertyProps, "draft" | "path" | "error">) {
  const chosen = Array.isArray(draft) ? draft.filter((item) => typeof item === "string") : [];
  const problems = [path, ...chosen.map((_, index) => `${path}[${index}]`)];
  return { chosen, problem: problems.map((path) => problemOf(error, path)).find(Boolean) };
}

/** Several members or teams. */
function People({ field, draft, onChange, path, schemas, error }: PropertyProps) {
  const { chosen, problem } = chosenIn({ draft, path, error });
  const help = peopleHelp(field, schemas);
  return (
    <Group field={field} problem={problem ?? null}>
      <PeopleInput {...{ field, label: named(field.labels), chosen, onChange, schemas }} />
      {help && <span className="muted">{help}</span>}
    </Group>
  );
}

/** Several records. */
function Records({ field, draft, onChange, path, schemas, error }: PropertyProps) {
  const { chosen, problem } = chosenIn({ draft, path, error });
  return (
    <Group field={field} problem={problem ?? null}>
      <LinksInput {...{ field, label: named(field.labels), chosen, onChange, schemas }} />
    </Group>
  );
}

/** Several values of a list: those chosen, then the others to add. */
function Several({ field, draft, onChange, path, schemas, error }: PropertyProps) {
  const { chosen, problem } = chosenIn({ draft, path, error });
  const all = listOf(field, schemas)?.values ?? [];
  const left = keyOptions(all).filter(({ value }) => !chosen.includes(value));
  const name = named(field.labels);
  return (
    <Group field={field} problem={problem ?? null}>
      {chosen.length > 0 && (
        <ul className="chosen">
          {chosen.map((key) => {
            const text = valueText(field, key, schemas);
            const withdrawn = withdrawnIn(field, key, schemas).length > 0;
            return (
              <li key={key} className={withdrawn ? "to-change" : undefined}>
                {text}
                {withdrawn && ` · ${t.records.stillToChange}`}
                <button
                  type="button"
                  aria-label={t.common.removeThis(text)}
                  onClick={() => onChange(chosen.filter((other) => other !== key))}
                >
                  <span aria-hidden="true">✕</span>
                </button>
              </li>
            );
          })}
        </ul>
      )}
      <select
        aria-label={t.schemas.addTo(name)}
        disabled={left.length === 0}
        value=""
        onChange={(event) => onChange([...chosen, event.target.value])}
      >
        <option value="">{all.length === 0 ? t.schemas.emptyList : t.objects.choose}</option>
        {left.map(({ value, label }) => (
          <option key={value} value={value}>
            {label}
          </option>
        ))}
      </select>
    </Group>
  );
}

function Group({
  field,
  problem,
  children,
}: {
  field: Field;
  problem: string | null;
  children: React.ReactNode;
}) {
  return (
    <fieldset>
      <legend>
        {named(field.labels)}
        {!field.required && <span className="optional"> {t.common.optional}</span>}
      </legend>
      {children}
      {problem && <span className="error">{problem}</span>}
    </fieldset>
  );
}

function Structure({ field, draft, onChange, path, schemas, error }: PropertyProps) {
  return (
    <ExtendedInput
      schemas={schemas}
      error={error}
      fields={nestedFields(field, schemas)}
      drafts={typeof draft === "object" && !Array.isArray(draft) ? draft : {}}
      onChange={onChange}
      path={path}
    />
  );
}

function Simple({ field, label, draft, onChange, path, help, schemas, error }: PropertyProps & { label: string }) {
  const value = typeof draft === "string" ? draft : "";
  const saved = useContext(SavedRow);
  // Once it was a mask, what is typed in its place goes there too.
  const [mask, setMask] = useState(isMask(field, value) ? value : null);
  if (isMask(field, value) && value !== mask) setMask(value);
  if (field.type === "link") {
    const problem = problemOf(error, path);
    return <LinkInput {...{ field, label, value, onChange, schemas }} error={problem} />;
  }
  const labeled = {
    label,
    help: [help, field.format === "mermaid" && t.schemas.diagramExample, expected(field, schemas)].filter(Boolean).join(" ") || undefined,
    optional: !field.required && !field.multiple,
    error: problemOf(error, path),
  };
  const common = { ...labeled, value, onChange, required: field.required && !field.multiple };
  if (mask !== null) return <MaskedInput {...{ field, mask, value, onChange, labeled }} />;
  switch (field.type) {
    case "number":
      return <TextInput {...common} inputMode="decimal" />;
    case "date":
      return <TextInput {...common} type="date" max="9999-12-31" />;
    case "boolean":
      if (field.always_one && saved[field.key] === true) {
        const yes = [{ value: "true", label: t.common.yes }];
        return <Select {...common} help={t.records.alwaysOne} options={yes} />;
      }
      return (
        <Select
          {...common}
          {...(field.only_one && { help: [labeled.help, t.records.onlyOne].filter(Boolean).join(" ") })}
          options={[
            { value: "", label: t.common.notFilled },
            { value: "true", label: t.common.yes },
            { value: "false", label: t.common.no },
          ]}
        />
      );
    case "list": {
      const offered = keyOptions(listOf(field, schemas)?.values ?? []);
      // Withdrawn since, it stays on the record that has it.
      const [withdrawn] = withdrawnIn(field, value, schemas);
      return (
        <Select
          {...common}
          options={[
            { value: "", label: t.common.notFilled },
            ...offered,
            ...(withdrawn ? [{ value, label: withdrawn, withdrawn: true as const }] : []),
          ]}
        />
      );
    }
    default:
      // One that was typed on several lines keeps them.
      if (field.format === "single_line" && !value.includes("\n")) return <TextInput {...common} />;
      return (
        <Labeled {...labeled}>
          {(attributes) => (
            <>
              <textarea
                {...attributes}
                rows={field.format === "mermaid" ? 10 : 5}
                {...(field.format === "mermaid" && { className: "diagram-code", spellCheck: false })}
                required={common.required}
                value={value}
                onChange={(event) => onChange(event.target.value)}
              />
              {field.format === "mermaid" && <DiagramPreview text={value} name={label} />}
            </>
          )}
        </Labeled>
      );
  }
}
