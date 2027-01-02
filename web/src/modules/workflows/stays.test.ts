import { expect, test } from "vitest";
import type { FollowedStay } from "../../api/types/FollowedStay.ts";
import { timesOf } from "./stays.ts";

const stay = (step: string, since: number, until: number | null): FollowedStay => ({
  step,
  labels: { fr: step },
  since: `2026-01-${String(since).padStart(2, "0")}T00:00:00Z`,
  until: until === null ? null : `2026-01-${String(until).padStart(2, "0")}T00:00:00Z`,
});

test("a step where a record comes back adds its times up, and tells the last one apart", () => {
  const stays = [stay("new", 1, 3), stay("quote", 3, 12), stay("new", 12, 13), stay("quote", 13, null)];
  const times = timesOf(stays, new Date("2026-01-22T00:00:00Z"));
  expect(times).toEqual([
    { step: "new", labels: { fr: "new" }, total: 3, now: null, passages: 2 },
    { step: "quote", labels: { fr: "quote" }, total: 18, now: 9, passages: 2 },
  ]);
});
