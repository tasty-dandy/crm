/** What becomes of the records that a passage finds or makes, as the person chooses it. */
import { ApiError } from "../../api/error.ts";
import type { RecordSettled } from "../../api/types/RecordSettled.ts";
import type { RecordToSettle } from "../../api/types/RecordToSettle.ts";

/** By key of action. */
export type Choices = { [action: string]: RecordSettled };

/** A new record, among what can be chosen: the others are chosen by their id. */
export const CREATE_ANYWAY = "create";

/** What has to be seen first, if this is why nothing was done. */
export const toSettle = (error: unknown): RecordToSettle[] | null =>
  error instanceof ApiError && error.reason?.reason === "records_to_settle"
    ? error.reason.records
    : null;

/** The ones that the CRM cannot tell. */
export const leftToChoose = (records: RecordToSettle[], chosen: Record<string, string>) =>
  records.filter(({ action, candidates }) => candidates.length > 0 && !chosen[action]);

/** What is sent: only for those that someone chose. */
export const choicesOf = (records: RecordToSettle[], chosen: Record<string, string>): Choices =>
  Object.fromEntries(
    records.flatMap(({ action, candidates }): [string, RecordSettled][] => {
      const one = chosen[action];
      if (!one || candidates.length === 0) return [];
      return [[action, one === CREATE_ANYWAY ? "create" : { use: one }]];
    }),
  );
