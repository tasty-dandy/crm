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

export interface Point {
  x: number;
  y: number;
}
/** Where a table is, whether it was moved or not. */
export interface Box extends Point {
  height: number;
}
export type Side = "left" | "right" | "top" | "bottom";

export const heightOf = ({ fields }: DiagramTable) => TITLE + fields.length * ROW + 2;

/** Top left corner of each table, before anyone moves it. */
export function positionsOf(tables: DiagramTable[]): Map<string, Point> {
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
export function sidesOf({ from, to }: DiagramLink, boxes: Map<string, Box>): [Side, Side] {
  const [start, end] = [boxes.get(from.table)!, boxes.get(to)!];
  if (end.x >= start.x + WIDTH) return ["right", "left"];
  if (start.x >= end.x + WIDTH) return ["left", "right"];
  // A field has nothing above it nor below it to leave from.
  if (!from.field) {
    if (end.y >= start.y + start.height) return ["bottom", "top"];
    if (start.y >= end.y + end.height) return ["top", "bottom"];
  }
  return ["right", "right"];
}
