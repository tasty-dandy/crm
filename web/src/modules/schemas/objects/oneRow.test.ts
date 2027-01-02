import { describe, expect, test } from "vitest";
import { changedOneRow, NO_ONE_ROW, oneRowToSend, oneRowValues } from "./oneRow.ts";

describe("a yes that a single row has", () => {
  const both = { only_one: true, always_one: true };

  test("only makes sense for a yes or no", () => {
    expect(oneRowToSend({ type: "boolean", multiple: false }, both)).toEqual(both);
    const none = { only_one: false, always_one: false };
    expect(oneRowToSend({ type: "text", multiple: false }, both)).toEqual(none);
    expect(oneRowToSend({ type: "boolean", multiple: true }, both)).toEqual(none);
    expect(oneRowToSend({ type: "boolean", multiple: false }, { only_one: false, always_one: true })).toEqual(none);
  });

  test("whoever asks it says again that they know, and « always » goes with it", () => {
    expect(changedOneRow("only_one", true)).toEqual({ only_one: true, only_known: undefined });
    expect(changedOneRow("only_one", false)).toMatchObject({ always_one: false });
    expect(changedOneRow("only_one.known", true)).toEqual({ only_known: true });
    expect(changedOneRow("required", true)).toBeNull();
    expect(oneRowValues(NO_ONE_ROW)).toMatchObject({ "only_one.known": false });
  });
});
