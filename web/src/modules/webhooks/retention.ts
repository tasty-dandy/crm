/** How long the messages of a service are kept, while it is typed. */
import type { RetentionAction } from "../../api/types/RetentionAction.ts";
import type { WebhookComparison } from "../../api/types/WebhookComparison.ts";
import type { WebhookRetentionInput } from "../../api/types/WebhookRetentionInput.ts";

export interface Draft {
  days: string;
  action: RetentionAction;
}

interface Saved {
  retention_days: number;
  retention_action: RetentionAction;
}

/** `usual`: what a new service has. */
export const retentionOf = (saved: Saved | undefined, usual: number): Draft => ({
  days: String(saved?.retention_days ?? usual),
  action: saved?.retention_action ?? "anonymise",
});

/** `null` when nothing is typed. What is no number of days is 0: the server says why it refuses it. */
export function daysOf(typed: string): number | null {
  if (typed.trim() === "") return null;
  const days = Number(typed);
  return Number.isSafeInteger(days) && Math.abs(days) < 2 ** 31 ? days : 0;
}

export const retentionInput = ({ days, action }: Draft): WebhookRetentionInput => ({
  days: daysOf(days),
  action,
});

export const sameRetention = (one: Draft, other: Draft) =>
  one.action === other.action && one.days.trim() === other.days.trim();

/** The places of a method that the version before does not have, as its structure tells them. */
export interface Fresh {
  /** All of it is new. */
  method: boolean;
  has: (path: string) => boolean;
}

export function freshIn(comparison: WebhookComparison | null, method: string): Fresh {
  if (comparison?.added.includes(method)) return { method: true, has: () => false };
  const added = (comparison?.fields ?? [])
    .filter(({ change, methods }) => change === "added" && methods.includes(method))
    .map(({ field }) => field);
  return {
    method: false,
    has: (path) => {
      // `lignes[ ].nom` is told `lignes.nom`, and `codes{ }.nom` is `codes.*.nom`.
      const plain = path.replaceAll("[ ]", "").replaceAll("{ }", ".*").replace(/^\./, "");
      return added.some((field) => plain === field || plain.startsWith(`${field}.`));
    },
  };
}
