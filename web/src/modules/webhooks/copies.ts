import type { Labels } from "../../api/types/Labels.ts";
import type { WebhookCopied } from "../../api/types/WebhookCopied.ts";
import type { WebhookCopyOffer } from "../../api/types/WebhookCopyOffer.ts";
import type { WebhookLooseKey } from "../../api/types/WebhookLooseKey.ts";

/** What someone chooses before a service starts with what another one has. */
export interface Accepted {
  offer: WebhookCopyOffer;
  sender: string;
  withTransactions: boolean;
  withSender: boolean;
}

export const accepted = (offer: WebhookCopyOffer, sender = ""): Accepted => ({
  offer,
  sender,
  withTransactions: offer.with_transactions,
  withSender: true,
});

export interface LooseStep extends WebhookLooseKey {
  method: string;
}

/** The steps that do not tell one sender from another: those that the CRM can change first. */
export function looseSteps(transactions: WebhookCopied[]): { fixed: LooseStep[]; left: LooseStep[] } {
  const all = transactions.flatMap(({ method, loose }) => loose.map((one) => ({ ...one, method })));
  return { fixed: all.filter(({ sender }) => sender), left: all.filter(({ sender }) => !sender) };
}

/** The fields that are made for the sender, once for each table. `name`: as people read it. */
export function newFields(steps: LooseStep[], name: (labels: Labels) => string) {
  const all = steps.flatMap(({ table, sender }) =>
    sender?.new ? [{ table: name(table), field: name(sender.names) }] : [],
  );
  const seen = new Set<string>();
  return all.filter(({ table, field }) => {
    const key = JSON.stringify([table, field]);
    return !seen.has(key) && seen.add(key);
  });
}

/** What the server is told of the keys: nothing when there is nothing to say. */
export const senderAnswer = (transactions: WebhookCopied[], withSender: boolean) =>
  transactions.some(({ loose }) => loose.length) ? withSender : null;
