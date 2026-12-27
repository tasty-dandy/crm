import type { Field } from "../../api/types/Field.ts";
import type { SchemaDetail } from "../../api/types/SchemaDetail.ts";
import { Button, Labeled, problemOf, Select, TextInput } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { type Draft, type DraftObject, draftOne, nestedFields } from "./values.ts";

interface Common {
  schemas: SchemaDetail[];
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

function Property({ field, draft, onChange, path, ...common }: PropertyProps) {
  const problem = problemOf(common.error, path);
  if (!field.multiple) {
    if (field.type !== "object") {
      return (
        <Simple
          {...common}
          field={field}
          label={field.label}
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
              <Simple {...props} label={`${field.label} ${index + 1}`} />
            )}
            <Button
              aria-label={`Retirer ${field.label} ${index + 1}`}
              onClick={() => onChange(items.filter((_, i) => i !== index))}
            >
              Retirer
            </Button>
          </div>
        );
      })}
      <div>
        <Button
          aria-label={`Ajouter : ${field.label}`}
          onClick={() => onChange([...items, draftOne(field, undefined, common.schemas)])}
        >
          <Icon name="plus" />
          {field.type === "object" ? "Ajouter une ligne" : "Ajouter une valeur"}
        </Button>
      </div>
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
        {field.label}
        {!field.required && <span className="optional"> (facultatif)</span>}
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

function Simple({ field, label, draft, onChange, path, help, error }: PropertyProps & { label: string }) {
  const value = typeof draft === "string" ? draft : "";
  const labeled = {
    label,
    help,
    optional: !field.required && !field.multiple,
    error: problemOf(error, path),
  };
  const common = { ...labeled, value, onChange, required: field.required && !field.multiple };
  switch (field.type) {
    case "number":
      return <TextInput {...common} inputMode="decimal" />;
    case "date":
      return <TextInput {...common} type="date" max="9999-12-31" />;
    case "boolean":
      return (
        <Select
          {...common}
          options={[
            { value: "", label: "Non renseigné" },
            { value: "true", label: "Oui" },
            { value: "false", label: "Non" },
          ]}
        />
      );
    case "choice": {
      // A choice since withdrawn stays readable.
      const choices = [...new Set(["", ...field.options, value])];
      return (
        <Select
          {...common}
          options={choices.map((choice) => ({ value: choice, label: choice || "Non renseigné" }))}
        />
      );
    }
    default:
      return (
        <Labeled {...labeled}>
          {(attributes) => (
            <textarea
              {...attributes}
              rows={value.includes("\n") || value.length > 80 ? 4 : 1}
              required={common.required}
              value={value}
              onChange={(event) => onChange(event.target.value)}
            />
          )}
        </Labeled>
      );
  }
}
