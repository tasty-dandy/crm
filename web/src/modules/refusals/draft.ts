/** What can be typed for a rule that refuses an action. */
import type { Labels } from "../../api/types/Labels.ts";
import type { RefusalRuleUpdate } from "../../api/types/RefusalRuleUpdate.ts";
import type { Value } from "../../property-grid/index.ts";
import { LABELS, nameValues, renamed } from "../schemas/objects/naming.ts";

/** Empty until something is chosen. */
export type Draft = RefusalRuleUpdate;

export const MESSAGE = "message.";

export const NEW: Draft = {
  labels: {} as Labels,
  action: "",
  fields: [],
  guard: "",
  message: {} as Labels,
  roles: [],
};

export const valuesOf = ({ labels, action, guard, message }: Draft): Record<string, Value> => ({
  ...nameValues(labels),
  ...nameValues(message, MESSAGE),
  action: action || null,
  guard: guard || null,
});

export function changed(draft: Draft, key: string, value: Value): Draft {
  const labels = renamed(draft.labels, key, value, LABELS);
  if (labels) return { ...draft, labels };
  const message = renamed(draft.message, key, value, MESSAGE);
  if (message) return { ...draft, message };
  // Only what is edited has fields.
  if (key === "action") return { ...draft, action: String(value ?? ""), fields: [] };
  return draft;
}

/** With this one chosen, or not any more. */
export const withOne = (all: string[], one: string, chosen: boolean) =>
  chosen ? [...all.filter((other) => other !== one), one] : all.filter((other) => other !== one);
