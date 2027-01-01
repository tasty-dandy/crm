/** What someone settles of an import, before it is saved. */
import type { ImportColumn } from "../../api/types/ImportColumn.ts";
import type { ImportField } from "../../api/types/ImportField.ts";
import type { ImportForm } from "../../api/types/ImportForm.ts";
import type { ImportObject } from "../../api/types/ImportObject.ts";
import type { ImportReadColumn } from "../../api/types/ImportReadColumn.ts";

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

/** The rules that the columns are enough for. */
export function rulesFor({ rules }: ImportObject, rows: Row[]) {
  const filled = rows.map(({ column }) => column.field);
  return rules.filter(({ fields }) => fields.every((field) => filled.includes(field)));
}

/** Titles that the import expects and that this file does not have. */
export function goneFrom(columns: ImportColumn[], rows: Row[]): string[] {
  const same = (name: string) => name.trim().toLowerCase();
  const there = new Set(rows.map(({ column }) => same(column.name)));
  return columns
    .filter(({ name, field }) => field !== null && !there.has(same(name)))
    .map(({ name }) => name);
}
