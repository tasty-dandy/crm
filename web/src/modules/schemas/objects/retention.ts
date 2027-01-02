/** How long the records of an object are kept, in its grid. */
import type { OwnObject } from "../../../api/types/OwnObject.ts";
import type { OwnObjectUpdate } from "../../../api/types/OwnObjectUpdate.ts";
import type { Value } from "../../../property-grid/index.ts";

export type Retention = Pick<OwnObjectUpdate, "retention_years" | "retention_from">;

// As the server calls them.
const YEARS = "retention_years";
export const FROM = "retention_from";
const NO_LIMIT = "none";
const LAST_ACTIVITY = "last_activity";

export const retentionOf = ({ retention_years, retention_from }: OwnObject) => ({
  retention_years,
  retention_from,
});

/** Nothing for an object that is being made: it has none yet. */
export const retentionValues = (typed: Retention): Record<string, Value> =>
  typed.retention_years === undefined
    ? {}
    : {
        [YEARS]: typed.retention_years === null ? NO_LIMIT : `${typed.retention_years}`,
        [FROM]: typed.retention_from ?? LAST_ACTIVITY,
      };

export function changedRetention<Draft extends Retention>(
  draft: Draft,
  property: string,
  value: Value,
): Draft {
  if (property === YEARS) {
    const years = value === null || value === NO_LIMIT ? null : Number(value);
    // Without a duration, nothing is counted from anything.
    return { ...draft, retention_years: years, ...(years === null && { retention_from: null }) };
  }
  if (property !== FROM) return draft;
  return { ...draft, retention_from: value === LAST_ACTIVITY ? null : (value as string | null) };
}
