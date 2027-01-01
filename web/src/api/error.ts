import type { Failure, Reason } from "../i18n/words.ts";

/** Told to people by `messageOf`. */
export class ApiError extends Error {
  /** 0 when the server could not be reached. */
  readonly status: number;
  readonly failure: Failure;
  /** Path of the value refused, when one is to blame: `extended.sites[0].city`. */
  readonly field: string | null;
  /** Told by the server, when it can be more precise. */
  readonly reason: Reason | null;
  /** What was asked of the server. */
  call: { method: string; path: string } | null = null;
  /** Asks the same again in spite of the rules that refused it. Given by `overrides`. */
  insist: ((why: string) => void) | null = null;

  constructor(
    status: number,
    failure: Failure,
    field: string | null = null,
    reason: Reason | null = null,
  ) {
    super(reason?.reason ?? failure);
    this.status = status;
    this.failure = failure;
    this.field = field;
    this.reason = reason;
  }
}

/** Whether the server refused for this reason. */
export const isRefused = (error: unknown, reason: Reason["reason"]) =>
  error instanceof ApiError && error.reason?.reason === reason;
