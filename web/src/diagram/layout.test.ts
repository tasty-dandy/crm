import { expect, test } from "vitest";
import { anchored, framed, GRID, heightOf, linesOf, positionsOf, sidesOf, startOf, WIDTH } from "./layout.ts";
import type { DiagramLink, DiagramTable } from "./types.ts";

const table = (key: string, column: "left" | "right", fields = 2): DiagramTable => ({
  key,
  title: key,
  label: key,
  tone: "main",
  column,
  fields: Array.from({ length: fields }, (_, index) => ({
    key: `${index}`,
    label: "Nom",
    detail: "Texte",
  })),
});
const TABLES = [
  table("accounts", "left", 12),
  table("addresses", "right", 7),
  table("types", "right", 1),
  table("contacts", "left"),
];
const link = (from: string, to: string): DiagramLink => ({
  key: `${from}-${to}`,
  label: "",
  from: { table: from },
  to,
  ends: ["", ""],
});

test("tables of a column never overlap", () => {
  const positions = positionsOf(TABLES);
  expect(positions.get("accounts")).toEqual({ x: 0, y: 0 });
  expect(positions.get("addresses")!.y).toBe(0);
  expect(positions.get("contacts")!.x).toBe(0);
  expect(positions.get("contacts")!.y).toBeGreaterThan(heightOf(TABLES[0]!));
  expect(positions.get("types")!.y).toBeGreaterThan(heightOf(TABLES[1]!));
  expect(positions.get("types")!.x).toBe(positions.get("addresses")!.x);
});

test("who can add a field sees the tables at the same place", () => {
  const adding = TABLES.map((one) => ({ ...one, adding: "+" }));
  expect(positionsOf(adding)).toEqual(positionsOf(TABLES));
  expect(heightOf(adding[0]!)).toBeGreaterThan(heightOf(TABLES[0]!));
});

test("every table is on an anchor", () => {
  for (const { x, y } of positionsOf(TABLES).values()) expect([x % GRID, y % GRID]).toEqual([0, 0]);
  expect(anchored({ x: 49, y: -31 })).toEqual({ x: 40, y: -40 });
});

test("the tables are seen in the middle", () => {
  const room = { x: 10, y: 20, width: 1000, height: 600 };
  const box = { x: 300, y: -50, height: 200 };
  const centred = { x: 10 + (1000 - WIDTH) / 2 - 300, y: 20 + 200 + 50, zoom: 1 };
  expect(framed([box], room)).toEqual(centred);
  // Smaller to show all of it, but never too small to be read: then from the start.
  expect(framed([{ ...box, height: 750 }], room)).toMatchObject({ y: 20 + 40, zoom: 0.8 });
  const large = framed([{ ...box, height: 5000 }], room);
  expect(large).toMatchObject({ y: 20 + 50 * 0.75, zoom: 0.75 });
});

test("links take the shortest way round the tables", () => {
  const boxes = new Map(
    [...positionsOf(TABLES)].map(([key, position]) => {
      const height = heightOf(TABLES.find((one) => one.key === key)!);
      return [key, { ...position, height }];
    }),
  );
  const type = { ...link("addresses", "types"), from: { table: "addresses", field: "0" } };
  expect(sidesOf(link("accounts", "types"), boxes)).toEqual(["right", "left"]);
  expect(sidesOf(link("addresses", "accounts"), boxes)).toEqual(["left", "right"]);
  expect(sidesOf(type, boxes)).toEqual(["right", "right"]);
  expect(sidesOf(link("accounts", "contacts"), boxes)).toEqual(["bottom", "top"]);
  expect(sidesOf(link("contacts", "accounts"), boxes)).toEqual(["top", "bottom"]);

  // They follow the tables that are moved.
  boxes.set("types", { ...boxes.get("types")!, x: -400 });
  expect(sidesOf(type, boxes)).toEqual(["left", "right"]);
  boxes.set("contacts", { ...boxes.get("contacts")!, x: 600 });
  expect(sidesOf(link("contacts", "accounts"), boxes)).toEqual(["left", "right"]);
  // One over the other.
  boxes.set("contacts", { ...boxes.get("accounts")! });
  expect(sidesOf(link("contacts", "accounts"), boxes)).toEqual(["right", "right"]);
});

test("a table that is only passing goes below the others, that do not move", () => {
  const places = { accounts: { x: 400, y: 101 }, addresses: { x: -160, y: 300 } };
  const passing = ["deals", "quotes"].map((key) => ({ ...table(key, "left"), passing: true }));
  const start = startOf([...TABLES, ...passing], places);
  expect(start.get("accounts")).toEqual({ x: 400, y: 100 });
  const without = startOf(TABLES, places);
  for (const { key } of TABLES) expect(start.get(key)).toEqual(without.get(key));
  const bottom = Math.max(...TABLES.map((one) => start.get(one.key)!.y + heightOf(one)));
  expect(start.get("deals")!.x).toBe(-160);
  expect(start.get("deals")!.y).toBeGreaterThan(bottom);
  expect(start.get("quotes")!.x).toBeGreaterThan(start.get("deals")!.x + WIDTH);
});

test("a text is cut between its words", () => {
  expect(linesOf("si « Ticket matériel »", 12)).toEqual(["si « Ticket", "matériel »"]);
  expect(linesOf("si « Raccordements »", 12)).toEqual(["si", "« Raccordements »"]);
});
