/** How long a record was at each step of a workflow. */
import type { FollowedStay } from "../../api/types/FollowedStay.ts";
import type { Labels } from "../../api/types/Labels.ts";
import { between } from "../../ui/format.ts";

/** In days. */
export interface StepTime {
  step: string;
  labels: Labels;
  /** All the times that it was there. */
  total: number;
  /** Since it came back there. `null` if it is elsewhere. */
  now: number | null;
  passages: number;
}

/** One line for each step, in the order that the record came there first. */
export function timesOf(stays: FollowedStay[], now = new Date()): StepTime[] {
  const times = new Map<string, StepTime>();
  for (const { step, labels, since, until } of stays) {
    const before = times.get(step);
    const days = Math.max(between(since, until ?? now), 0);
    times.set(step, {
      step,
      // As it is called the last time.
      labels,
      total: (before?.total ?? 0) + days,
      now: until === null ? days : null,
      passages: (before?.passages ?? 0) + 1,
    });
  }
  return [...times.values()];
}
