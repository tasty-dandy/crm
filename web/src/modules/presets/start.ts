import type { AvailablePreset } from "../../api/types/AvailablePreset.ts";
import type { FillProposal } from "../../api/types/FillProposal.ts";
import type { Field } from "../../api/types/Field.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { type Draft, type DraftObject, draftsOf, type Values } from "../schemas/values.ts";

/** What a form contains, before anything is typed or after. */
export interface Content<Key extends string> {
  fields: Record<Key, string>;
  /** The custom properties. */
  extended: DraftObject;
}

/** What fills in a form: a preset, or what an outside service found. */
type Given = Pick<AvailablePreset, "fields" | "extended"> | Pick<FillProposal, "fields" | "extended">;

const PROPERTY = "extended.";
/** Name of a property among those a preset fills. */
export const propertyKey = (key: string) => PROPERTY + key;

/** What it fills: `country`, `extended.headcount`. */
export const filledBy = (preset: Given | null): string[] =>
  preset ? [...Object.keys(preset.fields), ...Object.keys(preset.extended).map(propertyKey)] : [];

/** The form as it opens: what it always has, then what the preset gives. */
export function startWith<Key extends string>(
  usual: Content<Key>,
  preset: Given | null,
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
    extended: { ...usual.extended, ...draftsOf(given, preset.extended as Values, schemas) },
  };
}

/** With what the new row has for sure, whatever the preset: what it was asked from. */
export function withGiven<Key extends string>(
  start: Content<Key>,
  given: Values,
  properties: Field[],
  schemas: ExtendedSchema[],
): Content<Key> {
  const known = properties.filter(({ key }) => given[key] !== undefined);
  return { ...start, extended: { ...start.extended, ...draftsOf(known, given, schemas) } };
}

const EMPTY = JSON.stringify("");
const plain = (draft: Draft | undefined) => {
  const text = JSON.stringify(draft ?? "");
  return text === "[]" ? EMPTY : text;
};

/** What is not typed yet, as another record has it: what is there stays. */
export function completed<Key extends string>(
  now: Content<Key>,
  from: Given,
  properties: Field[],
  schemas: ExtendedSchema[],
): Content<Key> {
  const all = startWith(now, from, properties, schemas);
  const kept = <Drafts extends DraftObject>(before: Drafts, after: Drafts) =>
    Object.fromEntries(
      Object.entries(after).map(([key, draft]) => [
        key,
        plain(before[key]) === EMPTY ? draft : before[key]!,
      ]),
    ) as Drafts;
  return { fields: kept(now.fields, all.fields), extended: kept(now.extended, all.extended) };
}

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

/**
 * With what was chosen among the results of a service: it replaces what is there. What another
 * result had given before goes, unless someone changed it since. `start`: how the form opened.
 */
export function chosen<Key extends string>(
  now: Content<Key>,
  start: Content<Key>,
  result: Given,
  before: Given | null,
  properties: Field[],
  schemas: ExtendedSchema[],
): Content<Key> {
  let left = now;
  if (before) {
    const changed = new Set(typedIn(now, startWith(start, before, properties, schemas)));
    const given = new Set(filledBy(before).filter((key) => !changed.has(key)));
    const without = <Drafts extends DraftObject>(now: Drafts, start: DraftObject, prefix = "") =>
      Object.fromEntries(
        Object.entries(now).map(([key, draft]) => [
          key,
          given.has(prefix + key) ? (start[key] ?? "") : draft,
        ]),
      ) as Drafts;
    left = {
      fields: without(now.fields, start.fields),
      extended: without(now.extended, start.extended, PROPERTY),
    };
  }
  return startWith(left, result, properties, schemas);
}
