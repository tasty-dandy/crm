import { expect, test } from "vitest";
import type { MessageQueue } from "../api/types/MessageQueue.ts";
import type { MessageState } from "../api/types/MessageState.ts";
import { type AskedFor, outcomeOf as outcomeAt, whenOf } from "./outcomes.ts";

const at = (minute: number) => new Date(2027, 0, 5, 10, minute).toISOString();
const queue = (...states: MessageState[]) =>
  ({
    newer: 0,
    messages: states.map((state, index) => ({ id: String(index), state, received_at: at(index * 20) })),
  }) as unknown as MessageQueue;
const asked: AskedFor = { id: "0", what: "replay", frees: 2, next: ["1", "2"], at: 1000 };
const outcomeOf = (one: AskedFor, messages: MessageQueue) => outcomeAt(one, messages, 1001);

test("what was read before it was asked for says nothing", () => {
  expect(outcomeAt(asked, queue("error", "waiting", "waiting"), 900)).toEqual({ is: "busy" });
});

test("what came of a replay is told once all that could follow did", () => {
  expect(outcomeOf(asked, queue("processing", "waiting", "waiting"))).toEqual({ is: "busy" });
  expect(outcomeOf(asked, queue("processed", "processing", "processing"))).toEqual({ is: "busy" });
  expect(outcomeOf(asked, queue("processed", "processed", "processed"))).toEqual({
    is: "done",
    nothing: false,
    followed: 2,
  });
  expect(outcomeOf(asked, queue("error", "waiting", "waiting"))).toEqual({ is: "failed" });
  expect(outcomeOf(asked, queue("processed", "processed", "error", "waiting"))).toEqual({
    is: "stopped",
    on: at(40),
    waiting: 1,
  });
});

test("the next ones follow one that is given up", () => {
  const given: AskedFor = { ...asked, what: "abandon" };
  expect(outcomeOf(given, queue("error", "waiting", "waiting"))).toEqual({ is: "busy" });
  expect(outcomeOf(given, queue("abandoned", "error", "waiting"))).toMatchObject({ is: "stopped", waiting: 1 });
  // One that came meanwhile is not waited for.
  expect(outcomeOf(given, queue("abandoned", "processed", "processed", "processing"))).toMatchObject({ is: "done" });
});

test("a message is named by its time, as precisely as need be", () => {
  const now = new Date(2027, 0, 5, 18);
  const second = (value: number) => ({ received_at: new Date(2027, 0, 5, 10, 0, value).toISOString() });
  const name = (all: { received_at: string }[], iso: string) => whenOf(all, now)(iso).replaceAll(/\s/g, " ");
  expect(name([{ received_at: at(0) }], at(0))).toBe("de 10:00");
  expect(name([second(4), second(9)], second(9).received_at)).toBe("de 10:00:09");
  expect(name([], new Date(2027, 0, 4, 9, 5).toISOString())).toBe("du 4 janvier à 09:05");
});
