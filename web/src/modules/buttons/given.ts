/** What the fields of an event can be given. */
import type { ButtonValue } from "../../api/types/ButtonValue.ts";
import type { Field } from "../../api/types/Field.ts";
import type { FieldSource } from "../../api/types/FieldSource.ts";

export type Given = { [key in string]: ButtonValue };

/** At first, people are asked for all that the event cannot do without. */
export const askedAtFirst = (fields: Field[]): Given =>
  Object.fromEntries(fields.filter(({ required }) => required).map(({ key }) => [key, { mode: "ask" }]));

/** One that the event cannot do without is asked for as soon as nothing is given to it. */
export const isAsking = (values: Given | undefined, fields: Field[] = []) =>
  Object.values(values ?? {}).some(({ mode }) => mode === "ask") ||
  fields.some(({ key, required }) => required && !values?.[key]);

export type Mode = ButtonValue["mode"] | "empty";

/** Another environment may not have the same records: a link is never set once and for all. */
const NEVER_FIXED: Field["type"][] = ["link", "file", "object"];

/** Where the value of a field can come from. `current` stays, whatever became of it. */
export function modesFor(field: Field, sources: FieldSource[], current: Mode): Mode[] {
  const possible: Record<Mode, boolean> = {
    empty: !field.required,
    ask: true,
    constant: !NEVER_FIXED.includes(field.type),
    copy: sources.some(({ suits }) => suits.includes(field.key)),
    text: field.type === "text" && !field.multiple,
  };
  return (["empty", "ask", "constant", "copy", "text"] as const).filter(
    (mode) => possible[mode] || mode === current,
  );
}

export function firstOf(mode: Mode, sources: FieldSource[]): ButtonValue | null {
  switch (mode) {
    case "empty":
      return null;
    case "ask":
      return { mode };
    case "constant":
      return { mode, value: null };
    case "copy":
      return { mode, source: sources[0]?.key ?? "" };
    case "text":
      return { mode, text: [] };
  }
}
