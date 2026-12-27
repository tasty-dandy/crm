import type { Choice } from "../../api/types/Choice.ts";
import type { Labels } from "../../api/types/Labels.ts";
import type { Language } from "../../api/types/Language.ts";

/** A choice being typed. */
export interface ChoiceRow {
  /** Tells the rows apart, on this page only. */
  id: number;
  /** What the records hold. Never changes, and nothing for a new choice. */
  value: string | null;
  labels: Labels;
}

let lastId = 0;
export const emptyRow = (): ChoiceRow => ({ id: ++lastId, value: null, labels: {} });

export function rowsOf(choices: Choice[]): ChoiceRow[] {
  return choices.length > 0 ? choices.map((choice) => ({ ...choice, id: ++lastId })) : [emptyRow()];
}

const names = (labels: Labels) => Object.values(labels).map((name) => name.trim());

/** Without the rows left empty. Those of existing choices stay, for the server to refuse. */
export function filledRows(rows: ChoiceRow[]): ChoiceRow[] {
  return rows.filter(({ value, labels }) => value !== null || names(labels).some(Boolean));
}

/** What to send. The value of a new choice is its first name, made unique. */
export function choicesOf(rows: ChoiceRow[], reference: Language): Choice[] {
  const taken = new Set(rows.flatMap(({ value }) => value ?? []));
  return rows.map(({ value, labels }) => {
    if (value !== null) return { value, labels };
    const name = labels[reference]?.trim() || names(labels).find(Boolean) || "";
    let unique = name;
    // The same name twice is left as it is: the server says so.
    for (let n = 2; taken.has(unique); n++) unique = `${name} ${n}`;
    taken.add(unique);
    return { value: unique, labels };
  });
}
