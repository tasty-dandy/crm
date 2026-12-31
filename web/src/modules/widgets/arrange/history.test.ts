import { expect, test } from "vitest";
import { askedBy, type History, type Moment, MOST, NOTHING, recorded, stepped } from "./history.ts";

const at = (version: string): Moment => ({
  draft: { version, sections: [], removed: [] },
  page: null,
});
const [a, b, c] = [at("a"), at("b"), at("c")];

test("each change is undone, the last one first, then put back", () => {
  const history = recorded(recorded(NOTHING, a), b);
  const once = stepped(history, c, "undo")!;
  expect(once.moment).toEqual(b);
  const twice = stepped(once.history, once.moment, "undo")!;
  expect(twice.moment).toEqual(a);
  expect(stepped(twice.history, twice.moment, "undo")).toBeNull();
  const back = stepped(twice.history, twice.moment, "redo")!;
  expect(back.moment).toEqual(b);
  const last = stepped(back.history, back.moment, "redo")!;
  expect(last.moment).toEqual(c);
  expect(last.history).toEqual(history);
  expect(stepped(last.history, last.moment, "redo")).toBeNull();
});

test("a new change forgets what was undone", () => {
  const { history, moment } = stepped(recorded(NOTHING, a), b, "undo")!;
  expect(recorded(history, moment)).toEqual({ past: [a], future: [] });
});

test("only the last changes are kept", () => {
  let history: History = NOTHING;
  for (let n = 0; n < MOST + 5; n++) history = recorded(history, at(String(n)));
  expect(history.past).toHaveLength(MOST);
  expect(history.past[0]).toEqual(at("5"));
});

test("the shortcuts of each system", () => {
  const NONE = { ctrlKey: false, metaKey: false, shiftKey: false, altKey: false };
  const ctrl = { ...NONE, ctrlKey: true };
  const cmd = { ...NONE, metaKey: true };
  expect(askedBy({ ...ctrl, key: "z" })).toBe("undo");
  expect(askedBy({ ...cmd, key: "z" })).toBe("undo");
  expect(askedBy({ ...ctrl, key: "Z", shiftKey: true })).toBe("redo");
  expect(askedBy({ ...cmd, key: "Z", shiftKey: true })).toBe("redo");
  expect(askedBy({ ...ctrl, key: "r" })).toBe("redo");
  expect(askedBy({ ...ctrl, key: "y" })).toBe("redo");
  // These still reload the page.
  expect(askedBy({ ...cmd, key: "r" })).toBeNull();
  expect(askedBy({ ...ctrl, key: "R", shiftKey: true })).toBeNull();
  // AltGr is Ctrl and Alt together.
  expect(askedBy({ ...ctrl, key: "z", altKey: true })).toBeNull();
  expect(askedBy({ ...NONE, key: "z" })).toBeNull();
});
