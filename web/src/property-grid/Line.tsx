import { useId } from "react";
import { RequiredMark } from "./RequiredMark.tsx";
import type { Choice, Control, Property, Texts, Value } from "./types.ts";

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
  if (property.type === "check") {
    return <Check property={property} value={value} onChange={onChange} error={error} id={id} />;
  }
  const { label, help, action, status, type } = property;
  const entered = type === "custom" || !property.readOnly;
  const control: Control = {
    id,
    "aria-labelledby": `${id}-label`,
    "aria-describedby":
      [error && `${id}-error`, help && `${id}-help`].filter(Boolean).join(" ") || undefined,
    "aria-invalid": error ? true : undefined,
  };
  const needed = neededIn(property, value);
  const mark = needed && <RequiredMark filled={needed.filled} title={texts.required} />;
  return (
    <div className="pg-line" data-property={property.key}>
      {entered && type !== "segmented" ? (
        <label id={`${id}-label`} htmlFor={id} className="pg-label">
          {label}
          {mark}
        </label>
      ) : (
        <span id={`${id}-label`} className="pg-label">
          {label}
          {mark}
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
        {/* Always there: a screen reader only tells what changes inside. */}
        {"status" in property && (
          <output htmlFor={id} className={`pg-status pg-status-${status?.tone}`}>
            {status?.text}
          </output>
        )}
        {help && (
          <p id={`${id}-help`} className="pg-help">
            {help}
          </p>
        )}
        {action && (
          <button type="button" className="pg-link" onClick={action.onClick}>
            {action.label}
          </button>
        )}
      </div>
    </div>
  );
}

/** Nothing to recall of a list that always has a choice, or of what is only read. */
function neededIn(property: Exclude<Property, { type: "check" }>, value: Value) {
  if (property.type === "custom") return property.needs;
  if (!property.required || property.readOnly) return undefined;
  const filled = value !== null && value !== "";
  const canBeEmptied = ["text", "number", "date"].includes(property.type);
  return filled && !canBeEmptied ? undefined : { filled };
}

type Entered = Exclude<Property, { type: "custom" | "check" }>;

function Check({
  property: { label, detail, disabled, help, status },
  value,
  onChange,
  error,
  id,
}: Pick<Props, "value" | "onChange" | "error"> & {
  property: Extract<Property, { type: "check" }>;
  id: string;
}) {
  const notes = [error && "error", detail && "detail", help && "help"].filter(Boolean);
  return (
    <div className="pg-check">
      <input
        type="checkbox"
        id={id}
        checked={value === true}
        // Still reached with the keyboard, to know why.
        aria-disabled={disabled || undefined}
        aria-describedby={notes.map((note) => `${id}-${note}`).join(" ") || undefined}
        aria-invalid={error ? true : undefined}
        onChange={({ target }) => !disabled && onChange(target.checked)}
      />
      <div>
        <label htmlFor={id}>{label}</label>
        {detail && (
          <p id={`${id}-detail`} className="pg-detail">
            {detail}
          </p>
        )}
        {error && (
          <p id={`${id}-error`} className="pg-error">
            {error}
          </p>
        )}
        {status && (
          <output htmlFor={id} className={`pg-status pg-status-${status.tone}`}>
            {status.text}
          </output>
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

function Shown({ property, text, id }: { property: Entered; text: string; id: string }) {
  const code = property.type === "text" && property.code ? "pg-code" : undefined;
  if (!property.onOpen) return <span className={code}>{text}</span>;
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
        {(value === null || !required) && (
          <option value="">{(type === "choice" && property.none) || texts.choose}</option>
        )}
        {inGroups(choices).map(({ group, choices }) =>
          group ? (
            <optgroup key={choices[0]!.value} label={group}>
              {choices.map(option)}
            </optgroup>
          ) : (
            choices.map(option)
          ),
        )}
      </select>
    );
  }

  const code = type === "text" && property.code;
  const written = {
    ...tied,
    className: code ? "pg-input pg-code" : "pg-input",
    ...(code && { spellCheck: false, autoCapitalize: "off", autoCorrect: "off" }),
  };
  if (type === "text" && property.multiline) {
    return (
      <textarea
        {...written}
        rows={3}
        aria-required={required}
        value={String(value ?? "")}
        onChange={({ target }) => onChange(target.value === "" ? null : target.value)}
      />
    );
  }

  return (
    <input
      {...written}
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

const option = ({ value, label, withdrawn }: Choice) => (
  <option key={value} value={value} hidden={withdrawn} disabled={withdrawn}>
    {label}
  </option>
);

function inGroups(choices: Choice[]): { group: string | undefined; choices: Choice[] }[] {
  const groups: { group: string | undefined; choices: Choice[] }[] = [];
  for (const choice of choices) {
    const last = groups.at(-1);
    if (last && last.group === choice.group) last.choices.push(choice);
    else groups.push({ group: choice.group, choices: [choice] });
  }
  return groups;
}
