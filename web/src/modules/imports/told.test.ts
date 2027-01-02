import { expect, test } from "vitest";
import type { ImportRun } from "../../api/types/ImportRun.ts";
import { doneOf, refusedBy, resultOf, toDoOf } from "./told.ts";

const run = (more: Partial<ImportRun>) =>
  ({
    state: "done", total: 10, created: 0, updated: 0, unchanged: 0, refused: 0, alike: 0, abandoned: 0,
    archived: 0, restored: 0, kept: 0, retrying: false, retried: 0, retried_entered: 0, retried_refused: 0, retried_alike: 0,
    ...more,
  }) as ImportRun;

test("the rows that wait come first, then those that were given up", () => {
  expect(resultOf(run({ created: 32, refused: 5, abandoned: 2 }))).toBe("32 créées, 5 refusées");
  expect(resultOf(run({ created: 32, abandoned: 2 }))).toBe("32 créées, 2 abandonnées");
  expect(resultOf(run({ alike: 4, refused: 5, abandoned: 2 }))).toBe("4 à trancher, 5 refusées");
  expect(refusedBy(run({ created: 32 }))).toBeNull();
});

test("only the rows that are tried again count while they are", () => {
  const again = run({ created: 7, refused: 3, retrying: true, retried: 3, retried_entered: 1, retried_refused: 1 });
  expect([doneOf(again), toDoOf(again)]).toEqual([2, 3]);
  expect(doneOf({ ...again, retried_alike: 1 })).toBe(3);
});

test("the rows that wait for someone, or that are left out, are done", () => {
  expect(doneOf(run({ created: 3, alike: 2, abandoned: 1 }))).toBe(6);
});
