import { expect, test } from "vitest";
import { linesOf, NO_FIELD, SAME, sent, sentAlike, withIgnored, withLevel, withLine } from "./ruleFields.ts";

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

test("a field is alike at a level, and ignores the words of a list", () => {
  const alike = withLevel({}, "name", "normal");
  expect(alike).toEqual({ name: { level: "normal", ignored: null } });
  const forms = withIgnored(alike, "name", "accounts.legal_forms");
  expect(withLevel(forms, "name", "strict")).toEqual({
    name: { level: "strict", ignored: "accounts.legal_forms" },
  });
  expect(withIgnored(forms, "name", "")).toEqual(alike);
  expect(withIgnored({}, "name", "accounts.legal_forms")).toEqual({});
  expect(withLevel(forms, "name", SAME)).toEqual({});
});

test("a field that left the rule is not compared any more", () => {
  const alike = withLevel(withLevel({}, "name", "strict"), "city", "strict");
  expect(Object.keys(sentAlike(alike, ["city"]))).toEqual(["city"]);
});
