/** What is typed for a service in Rust, and what it gives, as people read it. */
import type { RustChange } from "../../../api/types/RustChange.ts";
import type { RustField } from "../../../api/types/RustField.ts";
import { culture, t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import { calendarDate } from "../../../ui/format.ts";
import { readNumber } from "../../schemas/numbers.ts";

/** By key of what it takes. */
export type TypedValues = Record<string, string>;

const NUMBERS = ["number", "amount", "percentage"];

export const isNumber = ({ type }: Pick<RustField, "type">) => NUMBERS.includes(type);

/** What it is given: nothing for what is left empty. */
export function givenTo(inputs: RustField[], typed: TypedValues): Record<string, unknown> {
  const given = inputs.flatMap((input): [string, unknown][] => {
    const text = typed[input.key]?.trim();
    if (!text) return [];
    if (isNumber(input)) return [[input.key, readNumber(text) ?? text]];
    return [[input.key, input.type === "yes_no" ? text === "true" : text]];
  });
  return Object.fromEntries(given);
}

export const lacking = (inputs: RustField[], typed: TypedValues) =>
  inputs.filter(({ key, required }) => required && !typed[key]?.trim());

/** Whether one text is enough for it, as the server says it: only then can it fill in a table. */
export function isTyped(inputs: RustField[]): boolean {
  const required = inputs.filter((input) => input.required);
  if (required.length === 0) return inputs.filter(({ type }) => type === "text").length === 1;
  return required.length === 1 && required[0]!.type === "text";
}

/** An amount always has its cents. */
export function shownValue({ type, choices }: Pick<RustField, "type" | "choices">, value: string): string {
  switch (type) {
    case "number":
    case "amount":
    case "percentage": {
      const digits = { minimumFractionDigits: type === "amount" ? 2 : 0, maximumFractionDigits: 20 };
      // As a text: nothing of it is rounded.
      const told = new Intl.NumberFormat(culture, digits).format(value as Intl.StringNumericLiteral);
      return type === "percentage" ? t.rust.percent(told) : told;
    }
    case "yes_no":
      return value === "true" ? t.common.yes : t.common.no;
    case "date":
      return calendarDate(value);
    case "choice": {
      const choice = choices.find(({ key }) => key === value);
      return choice ? named(choice.labels) : value;
    }
    case "text":
      return value;
  }
}

/** What an input, an output or a refusal becomes. */
export function changeText(change: RustChange): string {
  const texts = t.rust.changes;
  const name = named(change.labels);
  const side = texts[change.side];
  switch (change.what) {
    case "added":
      return side.added(name, change.required);
    case "removed":
      return side.removed(name);
    case "type":
      return texts.type(name);
    case "now_required":
      return texts.nowRequired(name);
    case "now_optional":
      return texts.nowOptional(name);
    case "choices_added":
      return texts.choicesAdded(name, change.choices.map(named));
    case "choices_removed":
      return texts.choicesRemoved(name, change.choices.map(({ labels }) => named(labels)));
  }
}
