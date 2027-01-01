import { expect, it } from "vitest";
import type { DrawnPlace } from "../../api/types/DrawnPlace.ts";
import { HEIGHT, WIDTH } from "./drawing.ts";
import { type Drawing, pathOf, schemaOf, START, type Tie } from "./schema.ts";

const tie = (key: string, from: string, to: string, ...lines: string[]): Tie => ({
  key,
  from,
  to,
  lines: lines.length > 0 ? lines : [key],
});

/** The one of the mockup. */
const KEYS = ["new", "running", "solved", "waiting", "closed", "cancelled"];
const TIES = [
  tie("start", "new", "running", "Commencer"),
  tie("cancel", "new", "cancelled", "Annuler"),
  tie("solve", "running", "solved", "Clôturer", "si « Solution remplie »"),
  tie("wait", "running", "waiting", "Clôturer", "sinon"),
  tie("reopen", "solved", "running", "Rouvrir"),
  tie("message", "waiting", "running", "Message reçu"),
  tie("expires", "waiting", "closed", "expire après 15 jours"),
  tie("drop", "waiting", "cancelled", "Annuler"),
];

const shapesOf = ({ boxes }: Drawing) =>
  Object.values(boxes).map(({ x, y }) => ({ x, y, width: WIDTH, height: HEIGHT }));

/** Whether an arrow goes through a box. */
const isThrough = (points: DrawnPlace[], box: ReturnType<typeof shapesOf>[number]) =>
  points.slice(1).some((to, rank) => {
    const from = points[rank]!;
    return (
      Math.min(from.x, to.x) < box.x + box.width - 2 &&
      Math.max(from.x, to.x) > box.x + 2 &&
      Math.min(from.y, to.y) < box.y + box.height - 2 &&
      Math.max(from.y, to.y) > box.y + 2
    );
  });

function expectReadable(drawing: Drawing) {
  const boxes = shapesOf(drawing);
  for (const { key, points } of drawing.arrows) {
    expect(boxes.filter((box) => isThrough(points, box)), key).toEqual([]);
  }
  const labels = drawing.arrows.filter(({ key }) => key !== START).map(({ label }) => label);
  for (const [rank, one] of labels.entries()) {
    for (const other of labels.slice(rank + 1)) {
      expect(Math.abs(one.x - other.x) > 40 || Math.abs(one.y - other.y) > 22).toBe(true);
    }
  }
}

it("puts the first way on the right and the others below, and starts above", () => {
  const { boxes, start } = schemaOf(KEYS, TIES, {});
  expect(boxes["running"]!.y).toBe(boxes["new"]!.y);
  expect(boxes["running"]!.x).toBeGreaterThan(boxes["new"]!.x + WIDTH);
  expect(boxes["waiting"]!.x).toBe(boxes["running"]!.x);
  expect(boxes["waiting"]!.y).toBeGreaterThan(boxes["running"]!.y + HEIGHT);
  // The first way goes back: the next one has the place on the right.
  expect(boxes["closed"]!.y).toBe(boxes["waiting"]!.y);
  expect(start!.y).toBeLessThan(boxes["new"]!.y - HEIGHT);
});

it("draws each arrow apart, through no box", () => {
  const drawing = schemaOf(KEYS, TIES, {});
  expect(drawing.arrows).toHaveLength(TIES.length + 1);
  expectReadable(drawing);
  const { x, y, width, height } = drawing.around;
  for (const point of drawing.arrows.flatMap(({ points }) => points)) {
    expect(point.x >= x && point.x <= x + width && point.y >= y && point.y <= y + height).toBe(true);
  }
});

it("tells apart those between the same steps, either way, and to the same step", () => {
  const ties = [
    tie("a", "new", "running", "Commencer"),
    tie("b", "new", "running", "Commencer plus vite"),
    tie("c", "running", "new", "Revenir en arrière"),
    tie("d", "running", "new", "Compte · Modification"),
    tie("e", "running", "running", "Message reçu"),
  ];
  const { arrows } = schemaOf(["new", "running"], ties, {});
  const paths = new Set(arrows.map(({ points }) => pathOf(points)));
  expect(paths.size).toBe(6);
  expectReadable(schemaOf(["new", "running"], ties, {}));
  expect(arrows.at(-1)!.points.length).toBeGreaterThan(3);
});

it("keeps the steps that someone moved, and puts one that nothing leads to below", () => {
  const kept = { waiting: { x: 20, y: 400 }, gone: { x: 0, y: 0 } };
  const { boxes } = schemaOf([...KEYS, "alone"], TIES, kept);
  expect(boxes["waiting"]).toEqual(kept.waiting);
  expect(boxes["gone"]).toBeUndefined();
  const others = Object.entries(boxes).filter(([key]) => key !== "alone");
  expect(boxes["alone"]!.y).toBeGreaterThan(Math.max(...others.map(([, { y }]) => y)));
});

it("draws thirty steps soon enough to follow the hand", () => {
  const keys = Array.from({ length: 30 }, (_, rank) => `s${rank}`);
  const ties = keys.flatMap((key, rank) => [
    ...(rank < 29 ? [tie(`${key}.next`, key, keys[rank + 1]!)] : []),
    ...(rank % 3 === 0 && rank < 27 ? [tie(`${key}.skip`, key, keys[rank + 3]!)] : []),
    ...(rank > 5 && rank % 4 === 0 ? [tie(`${key}.back`, key, keys[rank - 4]!)] : []),
  ]);
  const before = performance.now();
  const { arrows } = schemaOf(keys, ties, {});
  expect(arrows).toHaveLength(ties.length + 1);
  // Far more than it takes, for a slow computer.
  expect(performance.now() - before).toBeLessThan(1000);
});
