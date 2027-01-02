/** Where the boxes of an automation are drawn, and the arrows between them. */
import type { AutomationBox } from "../../../api/types/AutomationBox.ts";
import type { DrawnPlace } from "../../../api/types/DrawnPlace.ts";
import {
  arranged,
  GRID,
  HEIGHT,
  isUpright,
  type Places,
  type Point,
  type Shape,
  type Side,
  WIDTH,
} from "../drawing.ts";
import { exitOf, OUTCOMES, type Outcome } from "./graph.ts";

/** Same sizes as in automations.css. */
export const END_WIDTH = 80;
export const END_HEIGHT = 40;
const COLUMN = 400;
const ROW = 180;

/** Where each box is: a success leads to the right, the rest below. */
export function placesOf(boxes: AutomationBox[], kept: Places): Places {
  const leads = new Map(
    boxes.map((box) => [
      box.key,
      // What fails is often shorter: it takes the place just below.
      (["succeeded", "failed", "started"] as const).flatMap((outcome) => {
        const way = box[outcome];
        return [way?.to, exitOf(way)].flatMap((to) =>
          to ? [{ to, below: outcome !== "succeeded" || to !== way?.to }] : [],
        );
      }),
    ]),
  );
  return arranged([...leads.keys()], (key) => leads.get(key)!, kept, { column: COLUMN, row: ROW });
}

export interface Arrow {
  /** « box_1.failed », « box_1.failed.exit », « start ». */
  key: string;
  /** Without it, it is where the automation starts. */
  box: string | null;
  outcome: Outcome | null;
  /** What it does once it was taken enough. */
  isExit: boolean;
  /** It goes back: how many times at most. `null` as long as nobody chose. */
  limit: { max: number | null } | null;
  /** Key of a box, or of an end. */
  to: string;
  from: Point;
  at: Point;
  /** Where its label is: just after the box that it leaves. */
  label: Point;
}

export interface Drawing {
  boxes: Places;
  /** Above the first box. */
  start: DrawnPlace | null;
  /** « Fin », by key of the arrow that leads there. */
  ends: Places;
  arrows: Arrow[];
}

const START = "·start";
const START_ABOVE = 140;

/** An arrow, before knowing where it is tied. */
type Tie = Pick<Arrow, "key" | "box" | "outcome" | "isExit" | "limit"> & { from: string; to: string };

/** All that is drawn. Nothing moves the ends nor the start: they follow the boxes. */
export function drawingOf(boxes: AutomationBox[], kept: Places): Drawing {
  const places = placesOf(boxes, kept);
  const shapes = new Map<string, Shape>(
    boxes.map(({ key }) => [key, { ...places[key]!, width: WIDTH, height: HEIGHT }]),
  );
  const first = boxes[0];
  let start: DrawnPlace | null = null;
  const ties: Tie[] = [];
  if (first) {
    const { x, y } = places[first.key]!;
    start = { x, y: y - START_ABOVE };
    shapes.set(START, { ...start, width: WIDTH, height: HEIGHT });
    ties.push({ key: START, box: null, outcome: null, isExit: false, limit: null, from: START, to: first.key });
  }
  const ends: Places = {};
  const end = (key: string, box: string): string => {
    const { x, y } = places[box]!;
    const spots = [
      { x: x + WIDTH - END_WIDTH, y: y + ROW },
      { x: x + WIDTH + 140, y: y + 12 },
      { x: x + WIDTH + 40, y: y + ROW },
      { x, y: y + ROW },
      { x: x - END_WIDTH - 140, y: y + 12 },
    ];
    const free = (spot: DrawnPlace) =>
      [...shapes.values()].every(
        (one) =>
          spot.x + END_WIDTH + GRID <= one.x ||
          one.x + one.width + GRID <= spot.x ||
          spot.y + END_HEIGHT + GRID <= one.y ||
          one.y + one.height + GRID <= spot.y,
      );
    const spot = spots.find(free) ?? spots[0]!;
    ends[key] = spot;
    shapes.set(key, { ...spot, width: END_WIDTH, height: END_HEIGHT });
    return key;
  };
  for (const box of boxes) {
    const { key } = box;
    const goesOn = OUTCOMES.some((outcome) => box[outcome]);
    for (const outcome of OUTCOMES) {
      const way = box[outcome];
      const name = `${key}.${outcome}`;
      const tie = { box: key, outcome, from: key, limit: null };
      if (!way) {
        // Only where one could wonder: a last box is the end itself.
        if (outcome === "succeeded" && goesOn) {
          ties.push({ ...tie, key: name, isExit: false, to: end(name, key) });
        }
        continue;
      }
      if (!shapes.has(way.to)) continue;
      ties.push({ ...tie, key: name, isExit: false, limit: way.limit && { max: way.limit.max }, to: way.to });
      if (!way.limit?.exit) continue;
      const last = exitOf(way);
      const exit = `${name}.exit`;
      if (last && !shapes.has(last)) continue;
      ties.push({ ...tie, key: exit, isExit: true, limit: { max: way.limit.max }, to: last ?? end(exit, key) });
    }
  }
  return { boxes: places, start, ends, arrows: tied(ties, shapes) };
}

/** Which sides an arrow leaves and reaches. */
function sidesOf(from: Shape, to: Shape): [Side, Side] {
  if (from === to) return ["right", "top"];
  const [below, above] = [to.y >= from.y + from.height, from.y >= to.y + to.height];
  const [right, left] = [to.x >= from.x + from.width, from.x >= to.x + to.width];
  // Side by side enough to go straight.
  if (below && !right && !left) return ["bottom", "top"];
  if (above && !right && !left) return ["top", "bottom"];
  if (above) return ["top", right ? "left" : "right"];
  if (right) return [below && to.x < from.x + from.width + 80 ? "bottom" : "right", "left"];
  if (left) return [below ? "bottom" : "left", below ? "top" : "right"];
  return ["right", "right"];
}

/** Those of a same side share it out, in the order of where they come from or go to. */
function tied(ties: Tie[], shapes: Map<string, Shape>): Arrow[] {
  interface Port {
    tie: Tie;
    end: "from" | "at";
    side: Side;
    /** The middle of what is at the other end. */
    far: number;
    offset: number;
  }
  const ports = ties.flatMap((tie): Port[] => {
    const [from, to] = [shapes.get(tie.from)!, shapes.get(tie.to)!];
    const [leaves, reaches] = sidesOf(from, to);
    const middle = (shape: Shape, side: Side) =>
      isUpright(side) ? shape.x + shape.width / 2 : shape.y + shape.height / 2;
    return [
      { tie, end: "from", side: leaves, far: middle(to, leaves), offset: 0 },
      { tie, end: "at", side: reaches, far: middle(from, reaches), offset: 0 },
    ];
  });
  const on = new Map<string, Port[]>();
  for (const port of ports) {
    const side = `${port.tie[port.end === "from" ? "from" : "to"]} ${port.side}`;
    on.set(side, [...(on.get(side) ?? []), port]);
  }
  for (const those of on.values()) {
    const { side, end, tie } = those[0]!;
    const shape = shapes.get(end === "from" ? tie.from : tie.to)!;
    const length = isUpright(side) ? shape.width : shape.height;
    // At both ends in the same order: they do not cross.
    those.sort((a, b) => a.far - b.far || a.tie.key.localeCompare(b.tie.key));
    those.forEach((port, rank) => {
      port.offset = (length * (rank + 1)) / (those.length + 1);
    });
  }
  /** Rank of the labels of a same side: they leave room for each other. */
  const labels = new Map<string, number>();
  return ties.map((tie, place) => {
    const [leaves, reaches] = [ports[2 * place]!, ports[2 * place + 1]!];
    const point = (shape: Shape, { side, offset }: Port): Point => ({
      side,
      x: side === "left" ? shape.x : side === "right" ? shape.x + shape.width : shape.x + offset,
      y: side === "top" ? shape.y : side === "bottom" ? shape.y + shape.height : shape.y + offset,
    });
    const from = point(shapes.get(tie.from)!, leaves);
    const at = point(shapes.get(tie.to)!, reaches);
    straighten(from, at, shapes.get(tie.from)!, shapes.get(tie.to)!, {
      from: on.get(`${tie.from} ${leaves.side}`)!.length === 1,
      at: on.get(`${tie.to} ${reaches.side}`)!.length === 1,
    });
    const side = `${tie.from} ${from.side}`;
    const rank = tie.outcome ? (labels.get(side) ?? 0) : 0;
    labels.set(side, rank + 1);
    const { from: _from, to, ...arrow } = tie;
    return { ...arrow, to, from, at, label: labelAt(from, rank) };
  });
}

/** Two sides that face each other: the one that is free moves, rather than bending the arrow. */
function straighten(
  from: Point,
  at: Point,
  leaves: Shape,
  reaches: Shape,
  free: { from: boolean; at: boolean },
) {
  const axis = isUpright(from.side) ? "x" : "y";
  if (isUpright(from.side) !== isUpright(at.side) || from[axis] === at[axis]) return;
  const MARGIN = 16;
  const inside = (shape: Shape, value: number) =>
    value >= shape[axis] + MARGIN &&
    value <= shape[axis] + (axis === "x" ? shape.width : shape.height) - MARGIN;
  if (free.at && inside(reaches, from[axis])) at[axis] = from[axis];
  else if (free.from && inside(leaves, at[axis])) from[axis] = at[axis];
}

function labelAt({ side, x, y }: Point, rank: number): Point {
  const away = 30 + (rank % 2) * 30;
  switch (side) {
    case "bottom":
      return { side, x, y: y + away };
    case "top":
      return { side, x, y: y - away };
    case "left":
      return { side, x: x - 14, y };
    case "right":
      return { side, x: x + 14, y };
  }
}
