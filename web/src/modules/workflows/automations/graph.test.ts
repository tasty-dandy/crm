import { expect, it } from "vitest";
import type { AutomationBox } from "../../../api/types/AutomationBox.ts";
import { exitsOf, limited, linked, newBox, startingAt, strays, unsureOf, withoutBox } from "./graph.ts";

const call = { service: "crm:create_record", context: {}, values: {} };
const boxes = (count: number) =>
  Array.from({ length: count }).reduce<AutomationBox[]>((all) => [...all, newBox(all, call)], []);

/** A ticket, then a message that is sent again, and what comes after both. */
const welcome = () => {
  const some = linked(linked(boxes(4), "box_1", "succeeded", "box_2"), "box_1", "failed", "box_3");
  const again = linked(some, "box_2", "failed", "box_2");
  return limited(again, "box_2", "failed", { max: 3, exit: { box: "box_4" } });
};

it("names the new boxes, and never twice the same", () => {
  const all = boxes(3);
  expect(all.map(({ key }) => key)).toEqual(["box_1", "box_2", "box_3"]);
  expect(newBox(withoutBox(all, "box_1"), call).key).toBe("box_4");
});

it("asks for a limit only where one goes back", () => {
  const chain = linked(linked(boxes(3), "box_1", "succeeded", "box_2"), "box_2", "failed", "box_3");
  expect(chain[1]!.failed).toEqual({ to: "box_3", limit: null });
  // Both parts are asked, on the way that closes the circle.
  const back = linked(chain, "box_3", "succeeded", "box_1");
  expect(back[2]!.succeeded).toEqual({ to: "box_1", limit: { max: null, exit: null } });
  expect(back[0]!.succeeded!.limit).toBeNull();
  // What was chosen stays when it goes back to another box.
  const chosen = limited(back, "box_3", "succeeded", { max: 2, exit: "end" });
  expect(linked(chosen, "box_3", "succeeded", "box_2")[2]!.succeeded).toEqual({
    to: "box_2",
    limit: { max: 2, exit: "end" },
  });
  // Nothing goes back any more: nothing is limited either.
  expect(linked(chosen, "box_1", "succeeded", null)[2]!.succeeded!.limit).toBeNull();
});

it("never proposes to go back again after the limit", () => {
  const all = welcome();
  expect(all[1]!.failed).toEqual({ to: "box_2", limit: { max: 3, exit: { box: "box_4" } } });
  // From the first one, everything leads to the message again.
  expect(exitsOf(all, "box_2", "failed")).toEqual(["box_3", "box_4"]);
});

it("tells the boxes that nothing leads to", () => {
  expect(strays(welcome())).toEqual([]);
  expect(strays(linked(welcome(), "box_1", "failed", null))).toEqual(["box_3"]);
  // What only comes after the last time counts.
  expect(strays(limited(welcome(), "box_2", "failed", { exit: "end" }))).toEqual(["box_4"]);
  expect(strays(startingAt(boxes(2), "box_2"))).toEqual(["box_1"]);
});

it("takes away what led to a box with it", () => {
  const without = withoutBox(welcome(), "box_4");
  // It has to be chosen again.
  expect(without[1]!.failed!.limit).toEqual({ max: 3, exit: null });
  expect(withoutBox(welcome(), "box_2")[0]!.succeeded).toBeNull();
});

it("tells the results that may not be there", () => {
  const uses = (fill: AutomationBox["values"][string]) =>
    welcome().map((box) => (box.key === "box_4" || box.key === "box_3" ? { ...box, values: { name: fill } } : box));
  const link = uses({ mode: "link", source: "made.box_1" });
  // The message only leaves once the ticket is made.
  expect(unsureOf(link, link[3]!)).toEqual([]);
  // This one comes when it could not be.
  expect(unsureOf(link, link[2]!)).toEqual(["box_1"]);
  const date = uses({ mode: "days_after", days: 2, source: "made.box_1.extended.day" });
  expect(unsureOf(date, date[2]!)).toEqual(["box_1"]);
  const text = uses({
    mode: "text",
    text: [{ text: "Bonjour " }, { hole: { source: "made.box_2.fields.name", look: "as_is", otherwise: null } }],
  } as never);
  expect(unsureOf(text, text[3]!)).toEqual(["box_2"]);
});
