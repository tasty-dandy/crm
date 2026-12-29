import { expect, test } from "vitest";
import { heightOf, positionsOf, sidesOf, widthOf } from "./layout.ts";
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
  expect(widthOf([TABLES[0]!])).toBeLessThan(widthOf(TABLES));
});

test("links take the shortest way round the tables", () => {
  expect(sidesOf(link("accounts", "types"), TABLES)).toEqual(["right", "left"]);
  expect(sidesOf(link("addresses", "accounts"), TABLES)).toEqual(["left", "right"]);
  expect(sidesOf(link("addresses", "types"), TABLES)).toEqual(["right", "right"]);
  expect(sidesOf(link("accounts", "contacts"), TABLES)).toEqual(["bottom", "top"]);
  expect(sidesOf(link("contacts", "accounts"), TABLES)).toEqual(["top", "bottom"]);
});
