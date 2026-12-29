import type { DiagramLink, DiagramTable } from "./types.ts";

/** Same sizes as in diagram.css. */
export const WIDTH = 190;
const TITLE = 34;
const ROW = 26;
/** Room for what is written at the ends of the links. */
const BETWEEN_COLUMNS = 88;
const BETWEEN_TABLES = 52;
/** Links of the right column go round on this side. */
const BESIDE = 66;

export type Side = "left" | "right" | "top" | "bottom";

export const heightOf = ({ fields }: DiagramTable) => TITLE + fields.length * ROW + 2;

/** Top left corner of each table. */
export function positionsOf(tables: DiagramTable[]): Map<string, { x: number; y: number }> {
  const next = { left: 0, right: 0 };
  return new Map(
    tables.map((table) => {
      const { column } = table;
      const position = { x: column === "left" ? 0 : WIDTH + BETWEEN_COLUMNS, y: next[column] };
      next[column] += heightOf(table) + BETWEEN_TABLES;
      return [table.key, position];
    }),
  );
}

export function widthOf(tables: DiagramTable[]): number {
  return tables.some(({ column }) => column === "right")
    ? 2 * WIDTH + BETWEEN_COLUMNS + BESIDE
    : WIDTH;
}

/** Where a link leaves the first table, and reaches the second one. */
export function sidesOf({ from, to }: DiagramLink, tables: DiagramTable[]): [Side, Side] {
  const at = (key: string) => tables.findIndex((table) => table.key === key);
  const [start, end] = [at(from.table), at(to)];
  if (tables[start]!.column !== tables[end]!.column) {
    return tables[start]!.column === "left" ? ["right", "left"] : ["left", "right"];
  }
  if (tables[start]!.column === "right") return ["right", "right"];
  return start < end ? ["bottom", "top"] : ["top", "bottom"];
}
