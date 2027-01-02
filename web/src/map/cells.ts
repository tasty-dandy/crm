/** What the maps draw of the cells of the globe (H3). Loaded with the map, never before. */
import {
  cellsToMultiPolygon,
  cellToChildren,
  cellToLatLng,
  cellToParent,
  getHexagonAreaAvg,
  getResolution,
  latLngToCell,
  polygonToCells,
  UNITS,
} from "h3-js";
import type { Box } from "./places.ts";

/** Around what the map shows: a map that goes round the globe shows all of it. */
function surface([west, south, east, north]: Box): number {
  const rad = Math.PI / 180;
  const width = Math.min(360, east - west) * rad;
  return 6371 ** 2 * width * (Math.sin(north * rad) - Math.sin(south * rad));
}

/** The cells of this level in there, or `null` when there would be more than `most`. */
export function cellsWithin(box: Box, level: number, most: number): string[] | null {
  if (surface(box) / getHexagonAreaAvg(level, UNITS.km2) > most) return null;
  const [west, south, east, north] = box;
  // By parts: one that is half of the globe wide could be either half.
  const parts = Math.max(1, Math.ceil((east - west) / 60));
  const step = (east - west) / parts;
  const found = new Set<string>();
  for (let part = 0; part < parts; part++) {
    const from = west + part * step;
    const ring: [number, number][] = [
      [south, from],
      [south, from + step],
      [north, from + step],
      [north, from],
    ];
    for (const cell of polygonToCells([ring], level)) found.add(cell);
  }
  return [...found];
}

/** The levels to draw in there: the smallest cells that are few enough, among those chosen. */
export function levelWithin(
  box: Box,
  { largest, smallest }: { largest: number; smallest: number },
  most: number,
): number | null {
  const seen = surface(box);
  for (let level = smallest; level >= largest; level--) {
    if (seen / getHexagonAreaAvg(level, UNITS.km2) <= most) return level;
  }
  return null;
}

/** The cell where this place is, by way of the smallest one: see `cells.rs` on the server. */
export const cellAt = (latitude: number, longitude: number, level: number, smallest: number) =>
  cellToParent(latLngToCell(latitude, longitude, smallest), level);

/** How many of the smallest cells it has. */
export const countInside = (cell: string, smallest: number) => 7 ** (smallest - getResolution(cell));

type Ring = [number, number][];

/** No line goes across the whole map for a cell on both sides of the 180th meridian. */
function unfolded(ring: Ring): Ring {
  const wide = ring.some(([x]) => x > 90) && ring.some(([x]) => x < -90);
  return wide ? ring.map(([x, y]) => [x < 0 ? x + 360 : x, y]) : ring;
}

/**
 * The true border of these cells together: that of the smallest ones inside. A large cell is not
 * quite a hexagon. `finer`: how many levels below are enough to see it at this size.
 */
export function outline(cells: string[], smallest: number, finer: number) {
  const inside = cells.flatMap((cell) => {
    const level = getResolution(cell);
    const wanted = Math.max(level, Math.min(smallest, level + finer));
    return wanted === level ? [cell] : cellToChildren(cell, wanted);
  });
  // All of the same level, or they would not be put together.
  const byLevel = new Map<number, string[]>();
  for (const cell of inside) {
    const level = getResolution(cell);
    const those = byLevel.get(level);
    if (those) those.push(cell);
    else byLevel.set(level, [cell]);
  }
  const coordinates = [...byLevel.values()].flatMap((those) =>
    cellsToMultiPolygon(those, true).map((polygon) => polygon.map((ring) => unfolded(ring as Ring))),
  );
  return { type: "MultiPolygon" as const, coordinates };
}

const kept = new Map<string, ReturnType<typeof outline>>();

/** That of a single one, kept for the next time. */
export function shapeOf(cell: string, smallest: number, finer: number) {
  const level = getResolution(cell);
  const key = `${cell}:${Math.max(level, Math.min(smallest, level + finer))}`;
  const known = kept.get(key);
  if (known) return known;
  const made = outline([cell], smallest, finer);
  if (kept.size > 60_000) kept.clear();
  kept.set(key, made);
  return made;
}

/** Each cell apart, with what tells them from the others. */
export const drawn = <P extends object>(
  cells: string[],
  smallest: number,
  finer: number,
  tell: (cell: string) => P,
) => ({
  type: "FeatureCollection" as const,
  features: cells.map((cell) => ({
    type: "Feature" as const,
    properties: { cell, ...tell(cell) },
    geometry: shapeOf(cell, smallest, finer),
  })),
});

/** Where to write the name of what has these cells: in the one that is closest to their middle. */
export function middleOf(cells: string[]): [number, number] {
  const centres = cells.map((cell) => cellToLatLng(cell));
  const mean = [0, 1].map((axis) => centres.reduce((sum, one) => sum + one[axis]!, 0) / centres.length);
  const far = ([latitude, longitude]: [number, number]) => (latitude - mean[0]!) ** 2 + (longitude - mean[1]!) ** 2;
  const [latitude, longitude] = centres.reduce((best, one) => (far(one) < far(best) ? one : best));
  return [longitude, latitude];
}

/** How far below to look for the border of cells, when this many are in sight. Seen from far, a
 * plain hexagon is the same to the eye. */
export const finerFor = (count: number) => (count > 200 ? 0 : count > 40 ? 2 : 3);
