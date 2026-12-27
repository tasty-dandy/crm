import { ApiError } from "../api/error.ts";
import { t } from "./index.ts";
import type { Reason } from "./words.ts";

/** What to tell a person about an error. */
export function messageOf(error: unknown): string {
  if (!(error instanceof ApiError)) return t.common.unexpected;
  const { failure, reason } = error;
  // A server more recent than this page may have others.
  const texts: Partial<Record<string, unknown>> = t.reasons;
  const text = reason && texts[reason.reason];
  if (typeof text === "function") return (text as (details: Reason) => string)(reason!);
  return typeof text === "string" ? text : (t.failures[failure] ?? t.common.unexpected);
}

/** What is wrong with a value, to show next to it. */
export function problemOf(error: unknown, field: string): string | null {
  return error instanceof ApiError && error.field === field ? messageOf(error) : null;
}
