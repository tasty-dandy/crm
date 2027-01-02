import { cellToLatLng, cellToParent, getResolution, latLngToCell } from "h3-js";
import { expect, test } from "vitest";
import { cellAt, cellsWithin, countInside, finerFor, levelWithin, outline } from "./cells.ts";
import { degrees, openedOn } from "./places.ts";

const FRANCE = openedOn("FR");

test("a country opens on its main land", () => {
  const [west, south, east, north] = FRANCE;
  expect([west, south, east, north].map(Math.round)).toEqual([-5, 41, 10, 51]);
  // Nowhere in particular.
  expect(openedOn("??")).toEqual(openedOn("!!"));
});

test("only as many cells as can be seen", () => {
  const most = 1500;
  expect(levelWithin(FRANCE, { largest: 4, smallest: 9 }, most)).toBe(4);
  expect(levelWithin([-1.7, 47.1, -1.4, 47.3], { largest: 4, smallest: 9 }, most)).toBe(8);
  expect(levelWithin([-180, -85, 180, 85], { largest: 4, smallest: 9 }, most)).toBeNull();
  const cells = cellsWithin(FRANCE, 4, most);
  expect(cells!.length).toBeGreaterThan(500);
  expect(cells!.length).toBeLessThan(most);
  expect(cellsWithin(FRANCE, 7, most)).toBeNull();
});

test("a place is in the cell that holds its smallest one", () => {
  const smallest = latLngToCell(47.2184, -1.5536, 9);
  expect(cellAt(47.2184, -1.5536, 5, 9)).toBe(cellToParent(smallest, 5));
  expect(countInside(cellAt(47.2184, -1.5536, 4, 9), 9)).toBe(16807);
});

test("the border of a large cell is that of the small ones inside", () => {
  const cell = latLngToCell(47.2184, -1.5536, 5);
  const plain = outline([cell], 9, 0).coordinates[0]![0]!;
  expect(plain).toHaveLength(7);
  const true_ = outline([cell], 9, 2).coordinates;
  expect(true_).toHaveLength(1);
  expect(true_[0]![0]!.length).toBeGreaterThan(40);
  // Never below the smallest.
  expect(outline([cell], 5, 2).coordinates[0]![0]).toHaveLength(7);
});

test("nothing goes across the map at the end of the world", () => {
  const cell = latLngToCell(65, 180, 3);
  const xs = outline([cell], 3, 0).coordinates.flat(2).map(([x]) => x!);
  expect(Math.max(...xs) - Math.min(...xs)).toBeLessThan(10);
  expect(getResolution(cell)).toBe(3);
  expect(Math.abs(cellToLatLng(cell)[1])).toBeGreaterThan(170);
});

test("the closer, the truer", () => expect([1000, 100, 10].map(finerFor)).toEqual([0, 2, 3]));

test("a latitude is typed as people write it", () => {
  expect(degrees("47,2184", 90)).toBe(47.2184);
  expect(degrees(" -1.55 ", 180)).toBe(-1.55);
  expect(degrees("", 90)).toBeNull();
  for (const wrong of ["91", "nord", "1e9"]) expect(degrees(wrong, 90)).toBeUndefined();
});
