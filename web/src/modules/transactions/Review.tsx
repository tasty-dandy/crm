/** What someone has to look at in a transaction that came with a new version of its contract. */
import type { TransactionShown } from "../../api/types/TransactionShown.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { textOf } from "../../i18n/messages.ts";
import { ownName } from "../../i18n/names.ts";
import type { Reason } from "../../i18n/words.ts";
import { Button, ErrorNote } from "../../ui/controls.tsx";
import { TRANSACTIONS, useTransactionChange, useTransactionReviews } from "./queries.ts";

export function Review({
  transaction: { id, module, version },
  changed,
  onChecked,
}: {
  transaction: TransactionShown;
  /** Something is typed: it is saved first. */
  changed: boolean;
  onChecked: () => Promise<void>;
}) {
  const texts = t.transactions.review;
  const { perform } = useTenant();
  const review = useTransactionReviews().data?.find((one) => one.id === id);
  const check = review?.check;
  const checked = useTransactionChange<void>(
    () => perform(check!, "POST", `${TRANSACTIONS}/${module}/${id}/checked`, { version }),
    { onDone: () => void onChecked() },
  );
  if (!review || review.state === "ready") return null;
  return (
    <section className="banner warm" aria-label={texts.states[review.state]}>
      <div className="stack tight">
        <strong>{texts.states[review.state]}</strong>
        <ul>
          {review.notes.map((note, index) => (
            <li key={index}>
              {texts.at(note.step, note.line)}
              {t.common.colon}
              {note.why === "unseen" ? texts.unseen : texts[note.why](note.field)}
            </li>
          ))}
        </ul>
        <ErrorNote error={checked.error} />
        {check && (
          <div className="row">
            <Button
              idle={check.off !== null || changed}
              busy={checked.isPending}
              onClick={() => checked.mutate()}
            >
              {ownName(check.names)}
            </Button>
            {check.off && <span>{textOf(check.off as Reason)}</span>}
          </div>
        )}
      </div>
    </section>
  );
}
