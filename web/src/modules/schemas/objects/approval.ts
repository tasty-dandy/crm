/** Who accepts what changes in a field, in the property grid. */
import type { Field } from "../../../api/types/Field.ts";
import type { FieldType } from "../../../api/types/FieldType.ts";
import type { SettledChanges } from "../../../api/types/SettledChanges.ts";
import type { Value } from "../../../property-grid/index.ts";

export interface Approval extends Pick<Field, "needs_approval" | "approvers"> {
  /** What becomes of the changes that wait, once nobody has to accept them. */
  waiting_changes?: SettledChanges | undefined;
}

export const NO_APPROVAL: Approval = { needs_approval: false, approvers: [] };

/** Of a role, before its id, in the words of the server. */
const ROLE = "approvers.";

export const approvalOf = ({ needs_approval, approvers }: Approval): Approval => ({
  needs_approval,
  approvers,
});

/** What the server takes: a group has none of its own. */
export const approvalToSend = (type: FieldType, { needs_approval, approvers }: Approval) => ({
  needs_approval: needs_approval && type !== "object",
  approvers,
});

export const approvalValues = (approval: Approval): Record<string, Value> => ({
  needs_approval: approval.needs_approval,
  waiting_changes: approval.waiting_changes ?? null,
  ...Object.fromEntries(approval.approvers.map((role) => [ROLE + role, true])),
});

/** The same once this property is changed. `null` when it is not about it. */
export function changedApproval(now: Approval, key: string, value: Value): Partial<Approval> | null {
  if (key === "needs_approval") return { needs_approval: value === true, waiting_changes: undefined };
  if (key === "waiting_changes") return { waiting_changes: value as SettledChanges };
  if (!key.startsWith(ROLE)) return null;
  const role = key.slice(ROLE.length);
  const others = now.approvers.filter((one) => one !== role);
  return { approvers: value === true ? [...others, role] : others };
}

export const sameApproval = (one: Approval, other: Approval) =>
  one.needs_approval === other.needs_approval &&
  one.approvers.length === other.approvers.length &&
  one.approvers.every((role) => other.approvers.includes(role));
