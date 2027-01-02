import { expect, test } from "vitest";

import { equal, keepTyped, withOwnIds } from "./typing.ts";

test("what is typed meanwhile stays, and the rest is what the server kept", () => {
  const sent = { name: " Avant ", key: null, labels: { fr: "Un" } };
  const saved = { name: "Avant", key: "one", labels: { fr: "Un", en: "One" } };
  expect(keepTyped<unknown>(sent, saved, sent)).toBe(saved);
  expect(keepTyped<unknown>(sent, saved, { ...sent, labels: { fr: "Deux" } })).toEqual({
    name: "Avant",
    key: "one",
    labels: { fr: "Deux", en: "One" },
  });
});

test("what was added, taken away or moved meanwhile stays so", () => {
  const [one, two, three] = [1, 2, 3].map((id) => ({ id, key: "", name: `${id}` }));
  const sent = [one, two];
  const saved = [
    { ...one!, key: "one" },
    { ...two!, key: "two" },
  ];
  expect(keepTyped(sent, saved, [two, three, one])).toEqual([saved[1], three, saved[0]]);
  expect(keepTyped(sent, saved, [{ ...two!, name: "deux" }])).toEqual([
    { id: 2, key: "two", name: "deux" },
  ]);
});

test("a list whose items have no name is kept whole once it changed", () => {
  expect(keepTyped(["a"], ["A"], ["a"])).toEqual(["A"]);
  expect(keepTyped(["a"], ["A"], ["a", "b"])).toEqual(["a", "b"]);
});

test("a field that is taken away does not come back", () => {
  const sent: Record<string, number> = { a: 1, b: 2 };
  expect(keepTyped(sent, sent, { a: 1 })).toEqual({ a: 1 });
  // And the server may forget one that was sent.
  expect(keepTyped(sent, { a: 1 }, { a: 3, b: 2 })).toEqual({ a: 3 });
});

test("the items keep the numbers of the screen", () => {
  const sent = { steps: [{ id: 4, events: [{ id: 2 }] }, { id: 1, events: [] }] };
  const saved = { steps: [{ id: 0, events: [{ id: 0 }] }, { id: 1, events: [] }] };
  expect(withOwnIds(sent, saved)).toEqual(sent);
  // Those of the server are its own.
  expect(withOwnIds({ id: "" }, { id: "abc" })).toEqual({ id: "abc" });
});

test("the key of an item is the one of the server once it is saved", () => {
  const sent = [{ id: 1, key: "one", name: "One" }];
  // Typed since: its key came from its name until then.
  const now = [{ id: 1, key: "two", name: "Two" }];
  expect(keepTyped(sent, sent, now)).toEqual([{ id: 1, key: "one", name: "Two" }]);
});

test("a list that the server kept otherwise does not mix its items", () => {
  const now = [{ id: 0, name: "a!" }, { id: 1, name: "b" }];
  const sent = [{ id: 0, name: "a" }, { id: 1, name: "b" }];
  expect(keepTyped(sent, [{ id: 0, name: "b" }], now)).toEqual(now);
});

test("the order of the fields and what is not defined change nothing", () => {
  expect(equal({ a: 1, b: Number.NaN }, { b: Number.NaN, a: 1, c: undefined })).toBe(true);
  expect(equal({ a: null }, {})).toBe(false);
});
