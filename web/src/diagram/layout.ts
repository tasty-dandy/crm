import type { DiagramLink, DiagramTable } from "./types.ts";

/** Same sizes as in diagram.css. */
export const WIDTH = 190;
const TITLE = 34;
export const ROW = 26;
/** Between two anchors: the top left corner of every table is on one. */
export const GRID = 20;
/** Room for what is written at the ends of the links. */
const BETWEEN_COLUMNS = 90;
const BETWEEN_TABLES = 52;

export interface Point {
  x: number;
  y: number;
}
/** Where a table is, whether it was moved or not. */
export interface Box extends Point {
  height: number;
}
export const anchored = ({ x, y }: Point): Point => ({
  x: Math.round(x / GRID) * GRID,
  y: Math.round(y / GRID) * GRID,
});

export type Side = "left" | "right" | "top" | "bottom";

export const heightOf = ({ fields, adding }: DiagramTable) =>
  TITLE + (fields.length + (adding ? 1 : 0)) * ROW + 2;

/** With the line that adds a field, even for those who do not have it: the tables are at the same place for everyone. */
const roomFor = ({ fields }: DiagramTable) => TITLE + (fields.length + 1) * ROW + 2;

/** Top left corner of each table, before anyone moves it. */
export function positionsOf(tables: DiagramTable[]): Map<string, Point> {
  const next = { left: 0, right: 0 };
  return new Map(
    tables.map((table) => {
      const { column } = table;
      const position = { x: column === "left" ? 0 : WIDTH + BETWEEN_COLUMNS, y: next[column] };
      next[column] += Math.ceil((roomFor(table) + BETWEEN_TABLES) / GRID) * GRID;
      return [table.key, position];
    }),
  );
}

/** The same with those that were moved. What is only passing goes below all the others. */
export function startOf(tables: DiagramTable[], places: Record<string, Point> = {}): Map<string, Point> {
  const staying = tables.filter(({ passing }) => !passing);
  const start = new Map(
    // Those kept before there were anchors go to the nearest one.
    [...positionsOf(staying)].map(([key, position]) => [
      key,
      places[key] ? anchored(places[key]) : position,
    ]),
  );
  const bottoms = staying.map((table) => start.get(table.key)!.y + roomFor(table));
  const left = Math.min(...[...start.values()].map(({ x }) => x));
  const below = anchored({ x: left, y: Math.max(...bottoms) + BETWEEN_TABLES });
  tables
    .filter(({ passing }) => passing)
    .forEach(({ key }, index) => {
      start.set(key, { x: below.x + index * (Math.ceil(WIDTH / GRID) + 2) * GRID, y: below.y });
    });
  return start;
}

/** Below, nothing can be read: the rest is reached by moving the diagram. */
const SMALLEST = 0.75;

interface Room extends Point {
  width: number;
  height: number;
}

/** Where to look from, to see every table in the middle of the room. Too large, from its start. */
export function framed(boxes: Iterable<Box>, room: Room): Point & { zoom: number } {
  const all = [...boxes];
  const left = Math.min(...all.map(({ x }) => x));
  const top = Math.min(...all.map(({ y }) => y));
  const width = Math.max(...all.map(({ x }) => x)) + WIDTH - left;
  const height = Math.max(...all.map((box) => box.y + box.height)) - top;
  const zoom = Math.min(1, Math.max(SMALLEST, Math.min(room.width / width, room.height / height)));
  return {
    x: room.x + Math.max(0, (room.width - width * zoom) / 2) - left * zoom,
    y: room.y + Math.max(0, (room.height - height * zoom) / 2) - top * zoom,
    zoom,
  };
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

/** How many letters of a note there is room for, between two columns. */
export const NOTE = 15;

/** A text cut between its words, but not inside the marks of a quotation, so that no line has more letters than this unless a word does. */
export function linesOf(text: string, letters: number): string[] {
  const lines: string[] = [];
  for (const word of text.split(/(?<!«) (?!»)/)) {
    const last = lines.at(-1);
    if (last !== undefined && last.length + 1 + word.length <= letters) {
      lines[lines.length - 1] = `${last} ${word}`;
    } else {
      lines.push(word);
    }
  }
  return lines;
}
