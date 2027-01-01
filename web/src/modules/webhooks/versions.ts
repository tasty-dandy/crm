/** The versions of the contract of a service, while someone goes from one to the next. */
import type { TransactionReview } from "../../api/types/TransactionReview.ts";
import type { TransactionReviewState } from "../../api/types/TransactionReviewState.ts";
import type { TransactionShown } from "../../api/types/TransactionShown.ts";
import type { WebhookComparison } from "../../api/types/WebhookComparison.ts";
import type { WebhookFieldChange } from "../../api/types/WebhookFieldChange.ts";
import type { WebhookMethodSource } from "../../api/types/WebhookMethodSource.ts";
import type { WebhookServiceView } from "../../api/types/WebhookServiceView.ts";
import type { WebhookUnknownVersion } from "../../api/types/WebhookUnknownVersion.ts";
import type { WebhookVersioningInput } from "../../api/types/WebhookVersioningInput.ts";
import { t } from "../../i18n/index.ts";
import { typeOf } from "./structure.ts";

/** Where the version is told, while it is typed. */
export interface Versioning {
  /** Empty: the messages do not tell it. */
  source: WebhookMethodSource | "";
  name: string;
  unknown: WebhookUnknownVersion;
}

export const versioningOf = (service?: WebhookServiceView): Versioning => ({
  source: service?.version_source ?? "",
  name: service?.version_name ?? "",
  unknown: service?.unknown_version ?? "error",
});

export const versioningInput = ({ source, name, unknown }: Versioning): WebhookVersioningInput => ({
  version_source: source || null,
  version_name: source ? name : null,
  unknown_version: unknown,
});

export const sameVersioning = (one: Versioning, other: Versioning) =>
  JSON.stringify(versioningInput(one)) === JSON.stringify(versioningInput(other));

export type Look = "removed" | "added" | "changed";

/** « Retiré client.email », « Modifié date : devient facultatif ». */
export interface Line {
  key: string;
  look: Look;
  /** What it is about, as the messages write it. Empty for the whole message. */
  name: string;
  method: boolean;
  about: string | null;
}

function aboutOf(change: WebhookFieldChange): string | null {
  const texts = t.webhooks.versions;
  switch (change.change) {
    case "added":
      return change.required ? t.webhooks.required : null;
    case "type": {
      const [before, after] = [typeOf(change.before), typeOf(change.after)];
      return before === after ? texts.otherType : texts.becomes(before, after);
    }
    case "optional":
      return texts.nowOptional;
    case "required":
      return texts.nowRequired;
    default:
      return null;
  }
}

/** What goes away first: that is what scripts miss. */
export function linesOf({ added, removed, fields }: WebhookComparison): Line[] {
  const ofMethod = (look: Look) => (name: string) => ({
    key: `method ${name}`,
    look,
    name,
    method: true,
    about: null,
  });
  const lines: Line[] = [
    ...removed.map(ofMethod("removed")),
    ...added.map(ofMethod("added")),
    ...fields.map((one) => ({
      key: `${one.change} ${one.field} ${one.methods.join(" ")}`,
      look: one.change === "removed" || one.change === "added" ? one.change : ("changed" as const),
      name: one.field,
      method: false,
      about: aboutOf(one),
    })),
  ];
  const ranks: Look[] = ["removed", "added", "changed"];
  return lines.sort((a, b) => ranks.indexOf(a.look) - ranks.indexOf(b.look));
}

/** How many transactions of a version there are in each state. One that nobody copied is ready. */
export function statesOf(
  service: string,
  version: string,
  transactions: TransactionShown[],
  reviews: TransactionReview[],
): [TransactionReviewState, number][] {
  const counts = new Map<TransactionReviewState, number>();
  for (const one of transactions) {
    if (one.service_id !== service || one.contract_version !== version) continue;
    const state = reviews.find(({ id }) => id === one.id)?.state ?? "ready";
    counts.set(state, (counts.get(state) ?? 0) + 1);
  }
  const order: TransactionReviewState[] = ["ready", "review", "check"];
  return order.flatMap((state) => {
    const count = counts.get(state);
    return count ? [[state, count] as [TransactionReviewState, number]] : [];
  });
}
