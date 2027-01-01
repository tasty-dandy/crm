import { expect, test } from "vitest";
import { linesOf, NO_FIELD, sent, withLine } from "./ruleFields.ts";

const CHOICES = ["name", "country", "status"].map((value) => ({ value, label: value }));
const offered = (fields: string[]) =>
  linesOf(CHOICES, fields, "Remove").map((line) => line.map(({ value }) => value));

test("a field is offered in one line only", () => {
  expect(offered([NO_FIELD])).toEqual([["name", "country", "status"]]);
  expect(offered(["name", NO_FIELD])).toEqual([
    ["name", "country", "status", "-"],
    ["country", "status", "-"],
  ]);
});

test("a line goes away, and an empty one is not sent", () => {
  expect(withLine(["name", "country"], 0, "-")).toEqual(["country"]);
  expect(withLine(["name", NO_FIELD], 1, "status")).toEqual(["name", "status"]);
  expect(sent(["name", NO_FIELD])).toEqual(["name"]);
});
