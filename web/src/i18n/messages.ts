import { ApiError } from "../api/error.ts";
import { t } from "./index.ts";
import type { Reason } from "./words.ts";

/** What to tell a person about an error. */
export function messageOf(error: unknown): string {
  if (!(error instanceof ApiError)) return t.common.unexpected;
  const { failure, reason } = error;
  return (reason && textOf(reason)) ?? t.failures[failure] ?? t.common.unexpected;
}

/** `null` for one that this page does not know: the server may be more recent. */
export function textOf(reason: Reason): string | null {
  const texts: Partial<Record<string, unknown>> = t.reasons;
  const text = texts[reason.reason];
  if (reason.reason === "action_failed") {
    // What the service itself has to say.
    const why = reason.cause && textOf(reason.cause as unknown as Reason);
    return t.reasons.action_failed({ ...reason, why: why || t.failures.invalid });
  }
  if (reason.reason === "box_failed") {
    const why = reason.cause && textOf(reason.cause as unknown as Reason);
    return t.reasons.box_failed({ ...reason, why: why || t.failures.invalid });
  }
  if (reason.reason === "formula_broken") {
    const why = textOf(reason.why as unknown as Reason);
    return t.reasons.formula_broken({ ...reason, why: why || t.failures.invalid });
  }
  if (typeof text === "function") return (text as (details: Reason) => string)(reason);
  return typeof text === "string" ? text : null;
}

/** What is wrong with a value, to show next to it. */
export function problemOf(error: unknown, field: string): string | null {
  return error instanceof ApiError && error.field === field ? messageOf(error) : null;
}
