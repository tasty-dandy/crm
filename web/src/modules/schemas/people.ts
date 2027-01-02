/** The fields that lead to members of the company or to teams, and not to records. */
import type { Field } from "../../api/types/Field.ts";

/** What such a field leads to. No object has these names. */
export const USER = "user";
export const TEAM = "team";

/** Whoever asks, or their team, in the address of a list. */
export const ME = "me";

export const leadsToPeople = ({ target }: Pick<Field, "target">) =>
  target === USER || target === TEAM;
