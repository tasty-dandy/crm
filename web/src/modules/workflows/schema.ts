/** Where the steps of a workflow are drawn, and the way that each arrow takes between them. */
import type { DrawnPlace } from "../../api/types/DrawnPlace.ts";
import {
  arranged,
  HEIGHT,
  isUpright,
  type Places,
  type Point,
  type Shape,
  type Side,
  WIDTH,
} from "./drawing.ts";

const STEPS = { column: 460, row: 200 };
const START_ABOVE = 140;
/** What leads to the first step. */
export const START = "·start";

/** Same sizes as in chart.css. */
export const LABEL_WIDTH = 180;
const LINE = 17;
const LETTER = 7;

/** An arrow, before knowing where it goes. */
export interface Tie {
  /** Different for each one. */
  key: string;
  from: string;
  to: string;
  /** What is written on it. */
  lines: string[];
}

export interface Arrow extends Tie {
  /** From one box to the other, in straight lines. */
  points: DrawnPlace[];
  /** The middle of what is written. */
  label: DrawnPlace;
}

export interface Drawing {
  boxes: Places;
  /** Above the first one. */
  start: DrawnPlace | null;
  arrows: Arrow[];
  /** All of it, the arrows that go around the boxes included. */
  around: Shape;
}

/** All that is drawn. `ties`: from a step to another one, in the order where they are tried. */
export function schemaOf(keys: string[], ties: Tie[], kept: Places): Drawing {
  const leadsOf = (key: string) => ties.filter(({ from }) => from === key);
  const boxes = arranged(keys, leadsOf, kept, STEPS);
  const shapes = new Map<string, Shape>(
    keys.map((key) => [key, { ...boxes[key]!, width: WIDTH, height: HEIGHT }]),
  );
  const first = keys[0];
  if (first === undefined) return { boxes, start: null, arrows: [], around: { x: 0, y: 0, width: WIDTH, height: HEIGHT } };
  const { x, y } = boxes[first]!;
  const start = { x, y: y - START_ABOVE };
  shapes.set(START, { ...start, width: WIDTH, height: HEIGHT });
  const all = [{ key: START, from: START, to: first, lines: [] }, ...ties];
  const there = all.filter(({ from, to }) => shapes.has(from) && shapes.has(to));
  const arrows = routed(there, shapes);
  return { boxes, start, arrows, around: boundsOfAll([...shapes.values()], arrows) };
}

function boundsOfAll(shapes: Shape[], arrows: Arrow[]): Shape {
  const corners = [
    ...shapes.flatMap(({ x, y, width, height }) => [{ x, y }, { x: x + width, y: y + height }]),
    ...arrows.flatMap(({ points }) => points),
    ...arrows
      .filter(({ lines }) => lines.length > 0)
      .flatMap(({ label: { x, y }, lines }) => {
        const { width, height } = sizeOf(lines);
        return [{ x: x - width / 2, y: y - height / 2 }, { x: x + width / 2, y: y + height / 2 }];
      }),
  ];
  const [xs, ys] = [corners.map(({ x }) => x), corners.map(({ y }) => y)];
  const [x, y] = [Math.min(...xs), Math.min(...ys)];
  return { x, y, width: Math.max(...xs) - x, height: Math.max(...ys) - y };
}

const SIDES: Side[] = ["right", "bottom", "left", "top"];
/** Where arrows are tied along a side: each place is for a single one. */
const SLOTS = { upright: [0.5, 0.3, 0.7, 0.15, 0.85], flat: [0.5, 0.25, 0.75] };
const LANES = [0, 1, 2];
/** What each fault of a way costs, in pixels of a longer one. */
const COST = { box: 4000, line: 1500, label: 1200, cross: 120, full: 500, turn: 40, lane: 30 };

/** One after the other, each by the best way that is left. */
function routed(ties: Tie[], shapes: Map<string, Shape>): Arrow[] {
  const solid = [...shapes.values()];
  const taken = new Set<string>();
  const lines: Line[] = [];
  const labels: Shape[] = [];
  const freeAt = (box: string, side: Side) => {
    const slots = isUpright(side) ? SLOTS.upright : SLOTS.flat;
    const rank = slots.findIndex((_, place) => !taken.has(`${box} ${side} ${place}`));
    return { place: slots[rank] ?? 0.5, isFull: rank < 0, name: `${box} ${side} ${rank}` };
  };
  return ties.map((tie) => {
    const [from, to] = [shapes.get(tie.from)!, shapes.get(tie.to)!];
    const size = sizeOf(tie.lines);
    let best: { cost: number; points: DrawnPlace[]; label: Shape; names: string[] } | null = null;
    for (const leaves of SIDES) {
      const out = freeAt(tie.from, leaves);
      for (const reaches of SIDES) {
        if (from === to && leaves === reaches) continue;
        const into = freeAt(tie.to, reaches);
        for (const lane of LANES) {
          const points = routeOf(tiedAt(from, leaves, out.place), tiedAt(to, reaches, into.place), lane);
          const its = linesOf(points);
          let cost = lengthOf(its) + COST.turn * (its.length - 1) + COST.lane * lane;
          cost += COST.full * (Number(out.isFull) + Number(into.isFull));
          cost += COST.box * count(solid, (one) => its.some((line) => enters(line, one)));
          cost += COST.label * count(labels, (one) => its.some((line) => enters(line, one)));
          cost += COST.line * count(lines, (one) => its.some((line) => follows(line, one)));
          cost += COST.cross * count(lines, (one) => its.some((line) => crosses(line, one)));
          if (best && cost >= best.cost) continue;
          const { label, isFree } = labelOn(its, size, solid, labels, lines);
          if (!isFree) cost += COST.label;
          if (!best || cost < best.cost) best = { cost, points, label, names: [out.name, into.name] };
        }
      }
    }
    const { points, label, names } = best!;
    for (const name of names) taken.add(name);
    lines.push(...linesOf(points));
    if (tie.lines.length > 0) labels.push(label);
    return { ...tie, points, label: { x: label.x + label.width / 2, y: label.y + label.height / 2 } };
  });
}

const count = <T>(all: T[], is: (one: T) => boolean) => all.reduce((sum, one) => sum + Number(is(one)), 0);

const sizeOf = (lines: string[]) => ({
  width: Math.min(LABEL_WIDTH, LETTER * Math.max(0, ...lines.map(({ length }) => length)) + 20),
  height: LINE * Math.max(1, lines.length) + 6,
});

function tiedAt({ x, y, width, height }: Shape, side: Side, place: number): Point {
  if (isUpright(side)) return { side, x: x + width * place, y: side === "top" ? y : y + height };
  return { side, x: side === "left" ? x : x + width, y: y + height * place };
}

const OUT = {
  left: { x: -1, y: 0 },
  right: { x: 1, y: 0 },
  top: { x: 0, y: -1 },
  bottom: { x: 0, y: 1 },
} satisfies Record<Side, DrawnPlace>;

/** From a side to another one, in straight lines. `lane`: another way, next to the first one. */
export function routeOf(from: Point, at: Point, lane: number): DrawnPlace[] {
  const away = 40 + 44 * lane;
  const outOf = ({ side, x, y }: Point) => ({ x: x + OUT[side].x * away, y: y + OUT[side].y * away });
  const [a, b] = [outOf(from), outOf(at)];
  /** How far something is in front of a side. */
  const ahead = ({ side, x, y }: Point, to: DrawnPlace) =>
    (to.x - x) * OUT[side].x + (to.y - y) * OUT[side].y;
  const isUp = isUpright(from.side);
  const between = (): DrawnPlace[] => {
    if (from.side === at.side) {
      if (isUp) {
        const y = from.side === "top" ? Math.min(a.y, b.y) : Math.max(a.y, b.y);
        return [{ x: from.x, y }, { x: at.x, y }];
      }
      const x = from.side === "left" ? Math.min(a.x, b.x) : Math.max(a.x, b.x);
      return [{ x, y: from.y }, { x, y: at.y }];
    }
    if (isUp !== isUpright(at.side)) {
      const corner = isUp ? { x: from.x, y: at.y } : { x: at.x, y: from.y };
      if (ahead(from, corner) >= away && ahead(at, corner) >= away) return [corner];
      return [a, isUp ? { x: b.x, y: a.y } : { x: a.x, y: b.y }, b];
    }
    // Side by side, the other lanes are on each side of the middle.
    const shift = [0, 36, -36][lane] ?? 0;
    const middle = { x: (from.x + at.x) / 2 + shift, y: (from.y + at.y) / 2 + shift };
    if (ahead(from, at) >= 80) {
      return isUp
        ? [{ x: from.x, y: middle.y }, { x: at.x, y: middle.y }]
        : [{ x: middle.x, y: from.y }, { x: middle.x, y: at.y }];
    }
    return isUp
      ? [a, { x: middle.x, y: a.y }, { x: middle.x, y: b.y }, b]
      : [a, { x: a.x, y: middle.y }, { x: b.x, y: middle.y }, b];
  };
  return straight([{ x: from.x, y: from.y }, ...between(), { x: at.x, y: at.y }]);
}

/** Without what is not a turn. */
const straight = (points: DrawnPlace[]) =>
  points
    .filter(({ x, y }, rank) => rank === 0 || x !== points[rank - 1]!.x || y !== points[rank - 1]!.y)
    .filter((point, rank, all) => {
      const [before, after] = [all[rank - 1], all[rank + 1]];
      if (!before || !after) return true;
      return !(
        (before.x === point.x && point.x === after.x) ||
        (before.y === point.y && point.y === after.y)
      );
    });

interface Line {
  from: DrawnPlace;
  to: DrawnPlace;
}

const linesOf = (points: DrawnPlace[]): Line[] =>
  points.slice(1).map((to, rank) => ({ from: points[rank]!, to }));

const lengthOf = (lines: Line[]) =>
  lines.reduce((sum, { from, to }) => sum + Math.abs(to.x - from.x) + Math.abs(to.y - from.y), 0);

const boundsOf = ({ from, to }: Line) => ({
  left: Math.min(from.x, to.x),
  right: Math.max(from.x, to.x),
  top: Math.min(from.y, to.y),
  bottom: Math.max(from.y, to.y),
});

/** It goes through something, and not only along its edge. */
function enters(line: Line, { x, y, width, height }: Shape): boolean {
  const { left, right, top, bottom } = boundsOf(line);
  const edge = 2;
  return (
    left < x + width - edge && right > x + edge && top < y + height - edge && bottom > y + edge
  );
}

const isVertical = ({ from, to }: Line) => from.x === to.x;

/** Both go the same way at nearly the same place: nobody could tell them apart. */
function follows(one: Line, other: Line): boolean {
  if (isVertical(one) !== isVertical(other)) return false;
  const [a, b] = [boundsOf(one), boundsOf(other)];
  const close = 12;
  const along = (start: number, end: number) => end - start > close;
  return isVertical(one)
    ? Math.abs(a.left - b.left) < close && along(Math.max(a.top, b.top), Math.min(a.bottom, b.bottom))
    : Math.abs(a.top - b.top) < close && along(Math.max(a.left, b.left), Math.min(a.right, b.right));
}

function crosses(one: Line, other: Line): boolean {
  if (isVertical(one) === isVertical(other)) return false;
  const [a, b] = [boundsOf(one), boundsOf(other)];
  return a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom;
}

const overlaps = (a: Shape, b: Shape) =>
  a.x < b.x + b.width + 4 && b.x < a.x + a.width + 4 && a.y < b.y + b.height + 4 && b.y < a.y + a.height + 4;

/** On the longest line first, and where it hides nothing if there is such a place. */
function labelOn(
  its: Line[],
  size: Pick<Shape, "width" | "height">,
  solid: Shape[],
  labels: Shape[],
  lines: Line[],
): { label: Shape; isFree: boolean } {
  const spots = its
    .toSorted((one, other) => lengthOf([other]) - lengthOf([one]))
    .flatMap(({ from, to }) =>
      [0.5, 0.35, 0.65, 0.2, 0.8].map((place) => ({
        ...size,
        x: from.x + (to.x - from.x) * place - size.width / 2,
        y: from.y + (to.y - from.y) * place - size.height / 2,
      })),
    );
  const isClear = (spot: Shape) => ![...solid, ...labels].some((one) => overlaps(spot, one));
  const clear = spots.filter(isClear);
  const best = clear.find((spot) => !lines.some((line) => enters(line, spot))) ?? clear[0];
  return { label: best ?? spots[0]!, isFree: best !== undefined };
}

/** The same with round turns, as it is drawn. */
export function pathOf(points: DrawnPlace[]): string {
  const towards = (from: DrawnPlace, to: DrawnPlace, by: number) => {
    const length = Math.hypot(to.x - from.x, to.y - from.y) || 1;
    return `${from.x + ((to.x - from.x) * by) / length} ${from.y + ((to.y - from.y) * by) / length}`;
  };
  const turns = points.slice(1, -1).map((point, rank) => {
    const [before, after] = [points[rank]!, points[rank + 2]!];
    const half = (to: DrawnPlace) => Math.hypot(to.x - point.x, to.y - point.y) / 2;
    const round = Math.min(8, half(before), half(after));
    return `L${towards(point, before, round)}Q${point.x} ${point.y} ${towards(point, after, round)}`;
  });
  const last = points.at(-1)!;
  return `M${points[0]!.x} ${points[0]!.y}${turns.join("")}L${last.x} ${last.y}`;
}
