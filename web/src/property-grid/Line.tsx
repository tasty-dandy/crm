import { useId } from "react";
import type { Control, Property, Texts, Value } from "./types.ts";

interface Props {
  property: Property;
  value: Value;
  onChange: (value: Value) => void;
  error: string | undefined;
  texts: Texts;
  locale: string;
}

/** A property: its name, then its value or the input that changes it. */
export function Line({ property, value, onChange, error, texts, locale }: Props) {
  const id = useId();
  const { label, help, type } = property;
  const entered = type === "custom" || !property.readOnly;
  const control: Control = {
    id,
    "aria-labelledby": `${id}-label`,
    "aria-describedby":
      [error && `${id}-error`, help && `${id}-help`].filter(Boolean).join(" ") || undefined,
    "aria-invalid": error ? true : undefined,
  };
  return (
    <div className="pg-line">
      {entered && type !== "segmented" ? (
        <label id={`${id}-label`} htmlFor={id} className="pg-label">
          {label}
        </label>
      ) : (
        <span id={`${id}-label`} className="pg-label">
          {label}
        </span>
      )}
      <div className="pg-value">
        {type === "custom" ? (
          property.render(control)
        ) : property.readOnly ? (
          <Shown property={property} text={textOf(property, value, texts, locale)} id={id} />
        ) : (
          <Input
            property={property}
            value={value}
            onChange={onChange}
            control={control}
            texts={texts}
          />
        )}
        {error && (
          <p id={`${id}-error`} className="pg-error">
            {error}
          </p>
        )}
        {help && (
          <p id={`${id}-help`} className="pg-help">
            {help}
          </p>
        )}
      </div>
    </div>
  );
}

type Entered = Exclude<Property, { type: "custom" }>;

function Shown({ property, text, id }: { property: Entered; text: string; id: string }) {
  if (!property.onOpen) return <span>{text}</span>;
  return (
    <button
      type="button"
      className="pg-link"
      aria-describedby={`${id}-label`}
      onClick={property.onOpen}
    >
      {text}
    </button>
  );
}

function textOf(property: Entered, value: Value, texts: Texts, locale: string): string {
  if (value === null) return "";
  if (typeof value === "boolean") return value ? texts.yes : texts.no;
  if (typeof value === "number") return value.toLocaleString(locale);
  if ("choices" in property) {
    return property.choices.find((choice) => choice.value === value)?.label ?? value;
  }
  if (property.type === "date") {
    const date = new Date(`${value}T00:00:00Z`);
    if (!Number.isNaN(date.getTime())) {
      return date.toLocaleDateString(locale, { dateStyle: "medium", timeZone: "UTC" });
    }
  }
  return value;
}

interface InputProps {
  property: Entered;
  value: Value;
  onChange: (value: Value) => void;
  control: Control;
  texts: Texts;
}

function Input({ property, value, onChange, control, texts }: InputProps) {
  const { type, required } = property;
  const { "aria-labelledby": _, ...tied } = control;

  if (type === "segmented") {
    return (
      <div {...control} role="radiogroup" aria-required={required} className="pg-segments">
        {property.choices.map((choice) => (
          <label key={choice.value}>
            <input
              type="radio"
              name={control.id}
              checked={value === choice.value}
              onChange={() => onChange(choice.value)}
            />
            <span>{choice.label}</span>
          </label>
        ))}
      </div>
    );
  }

  if (type === "boolean" || type === "choice") {
    const choices =
      type === "choice"
        ? property.choices
        : [
            { value: "true", label: texts.yes },
            { value: "false", label: texts.no },
          ];
    return (
      <select
        {...tied}
        className="pg-input"
        aria-required={required}
        value={value === null ? "" : String(value)}
        onChange={({ target }) =>
          onChange(
            target.value === "" ? null : type === "boolean" ? target.value === "true" : target.value,
          )
        }
      >
        {(value === null || !required) && <option value="">{texts.choose}</option>}
        {choices.map((choice) => (
          <option key={choice.value} value={choice.value}>
            {choice.label}
          </option>
        ))}
      </select>
    );
  }

  return (
    <input
      {...tied}
      className="pg-input"
      type={type}
      step={type === "number" ? "any" : undefined}
      aria-required={required}
      // A number stays one: as a text, "1.0" would become "1" before "1.05" is typed.
      value={typeof value === "number" ? value : String(value ?? "")}
      onChange={({ target }) =>
        onChange(target.value === "" ? null : type === "number" ? Number(target.value) : target.value)
      }
    />
  );
}
