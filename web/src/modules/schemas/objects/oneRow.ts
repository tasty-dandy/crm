/** Whether a single row of each record has a yes, in the property grid. */
import type { Field } from "../../../api/types/Field.ts";
import type { Value } from "../../../property-grid/index.ts";

export interface OneRow extends Pick<Field, "only_one" | "always_one"> {
  /** Whoever asks it while records have several has to say that they know. */
  only_known?: boolean | undefined;
}

export const NO_ONE_ROW: OneRow = { only_one: false, always_one: false, only_known: undefined };

export const oneRowOf = ({ only_one, always_one }: OneRow): OneRow => ({ only_one, always_one });

/** What the server takes: nothing for what is not a yes or no. */
export function oneRowToSend({ type, multiple }: Pick<Field, "type" | "multiple">, rule: OneRow) {
  const only_one = rule.only_one && type === "boolean" && !multiple;
  return { only_one, always_one: only_one && rule.always_one };
}

/** In the words of the server. */
const KNOWN = "only_one.known";

export const oneRowValues = (rule: OneRow): Record<string, Value> => ({
  only_one: rule.only_one,
  [KNOWN]: rule.only_known ?? false,
  always_one: rule.always_one,
});

/** What changes with this property. `null` when it is not about it. */
export function changedOneRow(key: string, value: Value): Partial<OneRow> | null {
  const yes = value === true;
  if (key === "only_one") return { only_one: yes, only_known: undefined, ...(!yes && { always_one: false }) };
  if (key === "always_one") return { always_one: yes };
  if (key === KNOWN) return { only_known: yes };
  return null;
}

export const sameOneRow = (one: OneRow, other: OneRow) =>
  one.only_one === other.only_one && one.always_one === other.always_one;
