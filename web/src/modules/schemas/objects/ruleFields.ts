/** The fields that a duplicate rule compares, one in each line of its grid. */
import type { Alike } from "../../../api/types/Alike.ts";
import type { AlikeLevel } from "../../../api/types/AlikeLevel.ts";
import type { Choice } from "../../../property-grid/index.ts";

/** A line where none is chosen yet. */
export const NO_FIELD = "";
/** Not a field: takes the line away. */
const REMOVE = "-";

/** What each line offers: its field, and those of no other line. */
export const linesOf = (choices: Choice[], fields: string[], remove: string): Choice[][] =>
  fields.map((field) => [
    ...choices.filter(({ value }) => value === field || !fields.includes(value)),
    ...(fields.length > 1 ? [{ value: REMOVE, label: remove }] : []),
  ]);

/** Once something is chosen in a line. */
export const withLine = (fields: string[], line: number, field: string): string[] =>
  field === REMOVE ? fields.toSpliced(line, 1) : fields.with(line, field);

/** Those that are chosen. */
export const sent = (fields: string[]) => fields.filter((field) => field !== NO_FIELD);

/** How the fields of a rule that are only alike are compared, by field. */
export type AlikeFields = Record<string, Alike>;

/** The level of a field that is not alike. */
export const SAME = "same";

/** Once a level is chosen for a field. */
export function withLevel(alike: AlikeFields, field: string, level: string): AlikeFields {
  const { [field]: before, ...others } = alike;
  if (level === SAME) return others;
  return { ...others, [field]: { level: level as AlikeLevel, ignored: before?.ignored ?? null } };
}

/** Once the list of the words to ignore is chosen for a field that is alike. */
export function withIgnored(alike: AlikeFields, field: string, ignored: string): AlikeFields {
  const before = alike[field];
  return before ? { ...alike, [field]: { ...before, ignored: ignored || null } } : alike;
}

/** Those of the fields that the rule still has. */
export const sentAlike = (alike: AlikeFields, fields: string[]): AlikeFields =>
  Object.fromEntries(Object.entries(alike).filter(([field]) => fields.includes(field)));
