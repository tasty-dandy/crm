import type { PublicFormField } from "../../api/types/PublicFormField.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { Checkbox, Select, TextInput } from "../../ui/controls.tsx";

/** What a form gives to a field without asking: an input of its type. */
export function PresetValue({
  field,
  value,
  onChange,
  error,
  readOnly,
}: {
  field: PublicFormField;
  value: unknown;
  onChange: (value: unknown) => void;
  error: string | null;
  readOnly: boolean;
}) {
  const label = named(field.labels);
  const { type, multiple, choices } = field;
  if (type === "boolean") {
    return <Checkbox label={label} checked={value === true} disabled={readOnly} onChange={onChange} />;
  }
  if (type === "choice" && multiple) {
    const chosen = Array.isArray(value) ? (value as string[]) : [];
    return (
      <fieldset className="stack tight">
        <legend>{label}</legend>
        {choices.map(({ key, labels }) => (
          <Checkbox
            key={key}
            label={named(labels)}
            checked={chosen.includes(key)}
            disabled={readOnly}
            onChange={(is) => onChange(is ? [...chosen, key] : chosen.filter((one) => one !== key))}
          />
        ))}
        {error && <span className="error">{error}</span>}
      </fieldset>
    );
  }
  const text = value === null || value === undefined ? "" : String(value);
  if (type === "choice") {
    return (
      <Select
        label={label}
        error={error}
        disabled={readOnly}
        value={text}
        onChange={onChange}
        options={[
          { value: "", label: t.objects.choose },
          ...choices.map(({ key, labels }) => ({ value: key, label: named(labels) })),
        ]}
      />
    );
  }
  return (
    <TextInput
      label={label}
      error={error}
      readOnly={readOnly}
      type={type === "date" ? "date" : type === "number" ? "number" : "text"}
      step={type === "number" ? "any" : undefined}
      value={text}
      onChange={(typed) => onChange(type === "number" && typed !== "" ? Number(typed) : typed)}
    />
  );
}
