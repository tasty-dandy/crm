import type { AvailablePreset } from "../../api/types/AvailablePreset.ts";
import type { Field } from "../../api/types/Field.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { type Draft, type DraftObject, draftsOf } from "../schemas/values.ts";

/** What a form contains, before anything is typed or after. */
export interface Content<Key extends string> {
  fields: Record<Key, string>;
  /** The custom properties. */
  extended: DraftObject;
}

const PROPERTY = "extended.";
/** Name of a property among those a preset fills. */
export const propertyKey = (key: string) => PROPERTY + key;

/** What it fills: `country`, `extended.headcount`. */
export const filledBy = (preset: AvailablePreset | null): string[] =>
  preset ? [...Object.keys(preset.fields), ...Object.keys(preset.extended).map(propertyKey)] : [];

/** The form as it opens: what it always has, then what the preset gives. */
export function startWith<Key extends string>(
  usual: Content<Key>,
  preset: AvailablePreset | null,
  properties: Field[],
  schemas: ExtendedSchema[],
): Content<Key> {
  if (!preset) return usual;
  const fields = { ...usual.fields };
  for (const key of Object.keys(fields) as Key[]) {
    const value = preset.fields[key];
    if (value !== undefined && value !== null) fields[key] = String(value);
  }
  const given = properties.filter(({ key }) => preset.extended[key] !== undefined);
  return {
    fields,
    extended: { ...usual.extended, ...draftsOf(given, preset.extended, schemas) },
  };
}

const EMPTY = JSON.stringify("");
const plain = (draft: Draft | undefined) => {
  const text = JSON.stringify(draft ?? "");
  return text === "[]" ? EMPTY : text;
};

/** Keys of what someone typed, that differs from how the form opened. */
export function typedIn<Key extends string>(now: Content<Key>, start: Content<Key>): string[] {
  const differs = (now: DraftObject, start: DraftObject) =>
    Object.keys({ ...start, ...now }).filter((key) => plain(now[key]) !== plain(start[key]));
  return [
    ...differs(now.fields, start.fields),
    ...differs(now.extended, start.extended).map(propertyKey),
  ];
}

/** Another preset: what was typed stays, the rest starts again. */
export function restarted<Key extends string>(
  now: Content<Key>,
  from: Content<Key>,
  to: Content<Key>,
): Content<Key> {
  const typed = new Set(typedIn(now, from));
  const kept = <Drafts extends DraftObject>(now: Drafts, prefix = "") =>
    Object.fromEntries(Object.entries(now).filter(([key]) => typed.has(prefix + key)));
  return {
    fields: { ...to.fields, ...kept(now.fields) },
    extended: { ...to.extended, ...kept(now.extended, PROPERTY) },
  };
}
