import { expect, it } from "vitest";
import { HEIGHT, WIDTH } from "../drawing.ts";
import { linked, limited, newBox } from "./graph.ts";
import { drawingOf, placesOf } from "./layout.ts";

const call = { service: "crm:create_record", context: {}, values: {} };

/** The one of the mockup: ticket, message, tell someone, wait, mark. */
function welcome() {
  let all = [newBox([], call)];
  while (all.length < 5) all = [...all, newBox(all, call)];
  all = linked(all, "box_1", "succeeded", "box_2");
  all = linked(all, "box_1", "failed", "box_3");
  all = linked(all, "box_2", "failed", "box_4");
  all = linked(all, "box_4", "succeeded", "box_2");
  return limited(all, "box_4", "succeeded", { max: 3, exit: { box: "box_5" } });
}

it("puts a success on the right, and the rest below", () => {
  const { box_1, box_2, box_3, box_4, box_5 } = placesOf(welcome(), {});
  expect(box_2!.y).toBe(box_1!.y);
  expect(box_2!.x).toBeGreaterThan(box_1!.x + WIDTH);
  expect([box_3!.x, box_4!.x, box_5!.x]).toEqual([box_1!.x, box_2!.x, box_2!.x]);
  expect(box_4!.y).toBeGreaterThan(box_2!.y + HEIGHT);
  expect(box_5!.y).toBeGreaterThan(box_4!.y + HEIGHT);
});

it("never puts a box over another one, and leaves where they are those that were moved", () => {
  const kept = { box_4: { x: 0, y: 180 } };
  const places = placesOf(welcome(), kept);
  expect(places.box_4).toEqual(kept.box_4);
  const all = Object.values(places);
  for (const [rank, one] of all.entries()) {
    for (const other of all.slice(rank + 1)) {
      expect(Math.abs(one.x - other.x) >= WIDTH || Math.abs(one.y - other.y) >= HEIGHT).toBe(true);
    }
  }
});

it("draws an arrow for each way, with what comes after the limit", () => {
  const { arrows, ends, start } = drawingOf(welcome(), {});
  const byKey = Object.fromEntries(arrows.map((arrow) => [arrow.key, arrow]));
  expect(start).not.toBeNull();
  expect(byKey["box_4.succeeded"]).toMatchObject({ to: "box_2", limit: { max: 3 }, isExit: false });
  expect(byKey["box_4.succeeded.exit"]).toMatchObject({ to: "box_5", isExit: true });
  // A success that leads nowhere is an end, where something else goes on.
  expect(Object.keys(ends)).toEqual(["box_2.succeeded"]);
  // Straight: both ends are at the same place across.
  const { from, at } = byKey["box_1.failed"]!;
  expect(from.x).toBe(at.x);
  // The one that goes back does not hide the one that comes.
  expect(byKey["box_4.succeeded"]!.from.x).not.toBe(byKey["box_2.failed"]!.at.x);
});

it("draws a box that does itself again", () => {
  let all = [newBox([], call)];
  all = [...all, newBox(all, call)];
  all = linked(all, "box_1", "failed", "box_1");
  const { arrows } = drawingOf(limited(all, "box_1", "failed", { max: 2, exit: "end" }), {});
  expect(arrows.find(({ key }) => key === "box_1.failed")).toMatchObject({
    from: { side: "right" },
    at: { side: "top" },
  });
});
