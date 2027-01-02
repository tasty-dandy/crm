import { expect, test } from "vitest";
import { changedRetention, retentionValues } from "./retention.ts";

const kept = { retention_years: 3, retention_from: "extended.ends_on" };

test("a duration is told as the server asks it", () => {
  expect(retentionValues(kept)).toEqual({
    retention_years: "3",
    retention_from: "extended.ends_on",
  });
  expect(retentionValues({ retention_years: null, retention_from: null })).toEqual({
    retention_years: "none",
    retention_from: "last_activity",
  });
  // An object that is being made has none.
  expect(retentionValues({})).toEqual({});
});

test("nothing is counted without a duration", () => {
  const change = (property: string, value: string) => changedRetention(kept, property, value);
  expect(change("retention_years", "10")).toEqual({ ...kept, retention_years: 10 });
  expect(change("retention_from", "last_activity")).toEqual({ ...kept, retention_from: null });
  expect(change("retention_years", "none")).toEqual({ retention_years: null, retention_from: null });
  expect(change("color", "red")).toBe(kept);
});
