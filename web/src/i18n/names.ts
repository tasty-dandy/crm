/** Names in several languages: those of the program, and those of the tenant. */
import { TABLES } from "../api/types/catalogue.ts";
import type { Labels } from "../api/types/Labels.ts";
import type { Language } from "../api/types/Language.ts";
import type { Names } from "../api/types/Names.ts";
import type { Title } from "../api/types/Title.ts";
import { culture, languageOf, reference } from "./index.ts";

export const ownName = (names: Names) => names[languageOf(culture)];

export type TableName = keyof typeof TABLES;

export function tableName(table: string): string {
  const found = Object.entries(TABLES).find(([target]) => target === table);
  return found ? ownName(found[1].names) : table;
}

/** Name of a column, if the table has it. */
export function columnName(table: string, column: string): string | undefined {
  const columns: Record<string, Names> = TABLES[table as TableName].columns;
  return columns[column] && ownName(columns[column]);
}

/** Names of some columns of a table, in this order. */
export function columnNames<Table extends TableName, Column extends string>(
  table: Table,
  columns: readonly (Column & keyof (typeof TABLES)[Table]["columns"])[],
): Record<Column, string> {
  const all = TABLES[table].columns as Record<string, Names>;
  return Object.fromEntries(columns.map((column) => [column, ownName(all[column]!)])) as Record<
    Column,
    string
  >;
}

/** A name given by the tenant: in this language, or in its own one. */
export function named(labels: Labels): string {
  return (
    labels[languageOf(culture)] ??
    labels[languageOf(reference)] ??
    // The language of the tenant has changed since.
    Object.values(labels)[0] ??
    ""
  );
}

/** The language that `named` takes, among those of the tenant. */
export const shownLanguage = (labels: Labels): Language => {
  const own = languageOf(culture);
  return labels[own] === undefined ? languageOf(reference) : own;
};

export const titleText = (title: Title) => (typeof title === "string" ? title : named(title));
