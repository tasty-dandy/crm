/** What someone settles of an import, before it is saved. */
import type { ImportColumn } from "../../api/types/ImportColumn.ts";
import type { ImportField } from "../../api/types/ImportField.ts";
import type { ImportForm } from "../../api/types/ImportForm.ts";
import type { ImportObject } from "../../api/types/ImportObject.ts";
import type { ImportPreset } from "../../api/types/ImportPreset.ts";
import type { ImportPresetField } from "../../api/types/ImportPresetField.ts";
import type { ImportReadColumn } from "../../api/types/ImportReadColumn.ts";
import { named } from "../../i18n/names.ts";

/** A column, with what the file says of it if one was read. */
export interface Row {
  column: ImportColumn;
  read: ImportReadColumn | null;
}

export const DATES: ImportForm[] = ["day_month_year", "month_day_year", "year_month_day"];
export const NUMBERS: ImportForm[] = ["comma", "point"];

/** What a cell can mean when it is a yes or a no. */
export const isWorded = ({ type }: ImportField) => type === "list" || type === "boolean";

/** Sends a column to another field, or nowhere, with what the file proposes for it. */
export function sentTo({ column, read }: Row, field: ImportField | undefined): Row {
  const { name } = column;
  const plain = { name, field: field?.field ?? null, clear: false, form: null, words: {}, by: null };
  if (!field) return { read, column: plain };
  const form =
    field.type === "date"
      ? (read?.date ?? DATES[0]!)
      : field.type === "number"
        ? (read?.number ?? NUMBERS[0]!)
        : null;
  const by = field.type === "link" ? (field.by[0]?.key ?? null) : null;
  return { read, column: { ...plain, form, by } };
}

/** The words of a column that someone can settle: those of the file, then those already settled. */
export function wordsOf({ column, read }: Row, field: ImportField): string[] {
  if (!isWorded(field)) return [];
  return [...new Set([...(read?.unknown[field.field] ?? []), ...Object.keys(column.words)])];
}

/** Says what a word means. Nothing: its rows are refused. */
export function withWord(column: ImportColumn, word: string, value: string): ImportColumn {
  const { [word]: _, ...others } = column.words;
  return { ...column, words: value ? { ...others, [word]: value } : others };
}

/** What the import says once for all the records that it makes, by field. */
export type Fixed = Record<string, string>;

/** Those that the person can choose, and the one that the import has already. */
export const presetsOf = ({ presets }: Pick<ImportObject, "presets">, current: ImportPreset | null) =>
  current && !presets.some(({ id }) => id === current.id) ? [...presets, current] : presets;

/** The fields that it has something for. */
const givenBy = (preset: ImportPreset | null) =>
  (preset?.fields ?? []).flatMap(({ field, value }) => (value === null ? [] : field));

export const isGivenBy = (preset: ImportPreset | null, { field }: ImportField) =>
  givenBy(preset).includes(field);

/** What wins over a field of a preset: the title of a column, or what the import says for all. */
export function winnerOver({ field }: ImportPresetField, rows: Row[], fixed: Fixed) {
  const row = rows.find(({ column }) => column.field === field);
  if (row) return { column: row.column.name };
  return fixed[field] ? "fixed" : null;
}

/** The rules that the columns are enough for, with what the import and its preset say for all. */
export function rulesFor(
  { rules }: Pick<ImportObject, "rules">,
  rows: Row[],
  fixed: Fixed,
  preset: ImportPreset | null = null,
) {
  const filled = new Set([...filledBy(rows, fixed), ...givenBy(preset)]);
  return rules.filter(({ fields }) => fields.every((field) => filled.has(field)));
}

/** A same rule is there for each type of e-mail: its name is told once. */
export const namesOf = (rules: ImportObject["rules"]) => [
  ...new Set(rules.map(({ labels }) => named(labels))),
];

const filledBy = (rows: Row[], fixed: Fixed) =>
  new Set([
    ...rows.flatMap(({ column }) => column.field ?? []),
    ...Object.keys(fixed).filter((field) => fixed[field]),
  ]);

const IN_CHARGE = "assigned_user_id";
const isOfAddress = (field: string) => field.startsWith("addresses.");

/** What the import can say itself: no column does, and an address needs one that does. */
export function fixableIn({ fields }: Pick<ImportObject, "fields">, rows: Row[]): ImportField[] {
  const filled = filledBy(rows, {});
  const address = [...filled].some(isOfAddress);
  return fields.filter(
    ({ field, fixable }) => fixable && !filled.has(field) && (address || !isOfAddress(field)),
  );
}

/** Asked without anyone adding it: a record has nobody in charge, and an address no type, otherwise. */
export const isAsked = ({ field, required }: ImportField) =>
  required || field === IN_CHARGE || isNeeded(field);

export const isNeeded = (field: string) => field === "addresses.kind";

/** What is sent: a column wins over what was said for all. */
export const fixedToSend = (object: Pick<ImportObject, "fields">, rows: Row[], fixed: Fixed): Fixed =>
  Object.fromEntries(
    fixableIn(object, rows).flatMap(({ field }) => (fixed[field] ? [[field, fixed[field]]] : [])),
  );

/** Titles that the import expects and that this file does not have. */
export function goneFrom(columns: ImportColumn[], rows: Row[]): string[] {
  const same = (name: string) => name.trim().toLowerCase();
  const there = new Set(rows.map(({ column }) => same(column.name)));
  return columns
    .filter(({ name, field }) => field !== null && !there.has(same(name)))
    .map(({ name }) => name);
}
