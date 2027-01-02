/** Boxes and arrows, for the charts of the workflows and of the automations. */
import type { DrawnPlace } from "../../api/types/DrawnPlace.ts";

/** Same sizes as in chart.css. */
export const WIDTH = 240;
export const HEIGHT = 64;
export const GRID = 20;

/** By key of what is drawn. */
export type Places = Record<string, DrawnPlace>;

/** Something drawn, by its first corner. */
export interface Shape extends DrawnPlace {
  width: number;
  height: number;
}

export type Side = "left" | "right" | "top" | "bottom";

/** Where an arrow is tied. */
export interface Point extends DrawnPlace {
  side: Side;
}

export const isUpright = (side: Side) => side === "top" || side === "bottom";

export const anchored = ({ x, y }: DrawnPlace): DrawnPlace => ({
  x: Math.round(x / GRID) * GRID,
  y: Math.round(y / GRID) * GRID,
});

const near = (a: DrawnPlace, b: DrawnPlace) =>
  Math.abs(a.x - b.x) < WIDTH + GRID && Math.abs(a.y - b.y) < HEIGHT + 2 * GRID;

/** Where a box leads. */
export interface Lead {
  to: string;
  /** It is put below instead of on the right. Without it, only the first new one goes there. */
  below?: boolean;
}

/** From a box to the next one, across then down. */
export interface Steps {
  column: number;
  row: number;
}

/**
 * Where each box is: what comes first leads to the right, the rest below. Those that someone moved
 * stay where they are, and the others make room.
 */
export function arranged(
  keys: string[],
  leadsOf: (key: string) => Lead[],
  kept: Places,
  { column, row }: Steps,
): Places {
  const places: Places = {};
  for (const key of keys) if (kept[key]) places[key] = kept[key];
  const put = (key: string, wanted: DrawnPlace, step: DrawnPlace) => {
    const place = { ...wanted };
    while (Object.values(places).some((other) => near(place, other))) {
      place.x += step.x;
      place.y += step.y;
    }
    places[key] = place;
  };
  const known = new Set(keys);
  const seen = new Set<string>();
  const from = (first: string) => {
    const next = [first];
    while (next.length > 0) {
      const key = next.shift()!;
      if (seen.has(key)) continue;
      seen.add(key);
      const { x, y } = places[key]!;
      let isTaken = false;
      for (const { to, below = isTaken } of leadsOf(key)) {
        if (!known.has(to)) continue;
        if (!places[to]) {
          if (below) put(to, { x, y: y + row }, { x: column, y: 0 });
          else put(to, { x: x + column, y }, { x: 0, y: row });
          isTaken = true;
        }
        next.push(to);
      }
    }
  };
  for (const key of keys) {
    if (seen.has(key)) continue;
    if (!places[key]) {
      // The first one, or one that nothing leads to: below the others.
      const bottom = Math.max(0, ...Object.values(places).map(({ y }) => y + row));
      const left = Math.min(...Object.values(places).map(({ x }) => x), Infinity);
      put(key, { x: Number.isFinite(left) ? left : 0, y: bottom }, { x: column, y: 0 });
    }
    from(key);
  }
  return places;
}
