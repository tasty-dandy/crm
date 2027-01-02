import { expect, test } from "vitest";
import { changedFileRules, fileRulesFor, fileValues, sameFileRules } from "./files.ts";

test("only a field for files says what it accepts", () => {
  expect(fileRulesFor("text")).toEqual({ accepts: null, max_size: null });
  const rules = fileRulesFor("file");
  expect(rules).toEqual({ accepts: "any", max_size: 10 });
  const images = changedFileRules(rules, "accepts", "images")!;
  expect(images).toEqual({ accepts: "images", max_size: 10 });
  expect(sameFileRules(rules, images)).toBe(false);
  expect(changedFileRules(images, "required", true)).toBeNull();
});

test("a size left empty is shown so, and refused by the server", () => {
  const emptied = changedFileRules(fileRulesFor("file"), "max_size", null)!;
  expect(emptied.max_size).toBe(-1);
  expect(fileValues(emptied)).toEqual({ accepts: "any", max_size: null });
});
