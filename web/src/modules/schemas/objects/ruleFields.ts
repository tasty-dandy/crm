/** The fields that a duplicate rule compares, one in each line of its grid. */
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
