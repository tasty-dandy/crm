/** A contract that another service has already: what was set there can be copied, if someone wants it. */
import { type ReactNode, useId, useState } from "react";
import type { WebhookCopied } from "../../api/types/WebhookCopied.ts";
import type { WebhookCopyOffer } from "../../api/types/WebhookCopyOffer.ts";
import type { WebhookWaiting } from "../../api/types/WebhookWaiting.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { problemOf, textOf } from "../../i18n/messages.ts";
import { named, ownName } from "../../i18n/names.ts";
import type { Reason } from "../../i18n/words.ts";
import { Button, Checkbox, ErrorNote, LinkButton, Radios, TextInput } from "../../ui/controls.tsx";
import { list } from "../../ui/format.ts";
import { type Accepted, type LooseStep, looseSteps, newFields, senderAnswer } from "./copies.ts";
import { PAGE, useServiceCopy } from "./queries.ts";
import { ChangeList } from "./Versions.tsx";

/** Under the contract that was just read. Nothing is done until someone says so. */
export function Proposal({
  offers,
  onAccept,
  onRefuse,
}: {
  offers: WebhookCopyOffer[];
  onAccept: (offer: WebhookCopyOffer) => void;
  onRefuse: () => void;
}) {
  const texts = t.webhooks.copies;
  const [id, setId] = useState(offers[0]!.id);
  const chosen = offers.find((one) => one.id === id) ?? offers[0]!;
  const [only] = offers;
  return (
    <section className="banner info webhook-copies" aria-label={texts.title}>
      <div className="stack tight">
        {offers.length === 1 ? (
          <strong>{only!.same ? texts.used(only!.name) : texts.otherVersion(only!.name)}</strong>
        ) : (
          <strong>{texts.usedBySeveral}</strong>
        )}
        <p>{texts.proposes}</p>
        {offers.length > 1 && (
          <Radios
            label={texts.which}
            value={id}
            onChange={setId}
            options={offers.map((one) => ({
              value: one.id,
              label: one.name,
              help: one.same ? texts.sameContract : texts.anotherVersion,
            }))}
          />
        )}
        <div className="row">
          <Button primary idle={chosen.copy.off !== null} onClick={() => onAccept(chosen)}>
            {texts.accept(chosen.name)}
          </Button>
          <Button onClick={onRefuse}>{texts.refuse}</Button>
        </div>
        {chosen.copy.off && <p>{textOf(chosen.copy.off as Reason)}</p>}
      </div>
    </section>
  );
}

/** What is copied, and what only the new service can say. */
export function Copy({
  value,
  onChange,
  onRefuse,
  error,
  busy,
}: {
  value: Accepted;
  onChange: (value: Accepted) => void;
  onRefuse: () => void;
  error: unknown;
  busy: boolean;
}) {
  const texts = t.webhooks.copies;
  const { path } = useTenant();
  const title = useId();
  const { offer, sender, withTransactions, withSender } = value;
  const { transactions, comparison } = offer;
  const count = transactions.length;
  const isTold = ["name", "sender"].some((field) => problemOf(error, field) !== null);
  return (
    <section className="stack" aria-labelledby={title}>
      <div className="stack tight">
        <h3 id={title}>{texts.from(offer.name)}</h3>
        <p>{texts.copied}</p>
        <p>{texts.notCopied}</p>
        <p className="muted">{texts.apart}</p>
        {offer.several && <p>{texts.version(offer.contract_version)}</p>}
      </div>
      {comparison && (
        <div className="stack tight">
          <h3>{texts.changes(offer.name)}</h3>
          <ChangeList comparison={comparison} />
          <p>{texts.reviewed}</p>
        </div>
      )}
      <TextInput
        label={t.webhooks.sender}
        help={texts.senderHelp}
        required
        autoComplete="off"
        spellCheck={false}
        autoCapitalize="off"
        placeholder="boutique-lyon"
        value={sender}
        onChange={(next) => onChange({ ...value, sender: next })}
        error={problemOf(error, "sender")}
      />
      {count > 0 &&
        (offer.with_transactions ? (
          <Checkbox
            label={texts.withTransactions(count)}
            help={texts.later}
            checked={withTransactions}
            onChange={(next) => onChange({ ...value, withTransactions: next })}
          />
        ) : (
          <p className="banner warm">{texts.withoutRight(count)}</p>
        ))}
      {withTransactions && (
        <SenderKeys
          transactions={transactions}
          other={offer.name}
          value={withSender}
          onChange={(next) => onChange({ ...value, withSender: next })}
        />
      )}
      <p>{texts.secretAfter}</p>
      {!isTold && <ErrorNote error={error} />}
      <div className="row">
        <Button type="submit" primary idle={offer.copy.off !== null} busy={busy}>
          {ownName(offer.copy.names)}
        </Button>
        <Button onClick={onRefuse}>{texts.refuse}</Button>
        <LinkButton to={path(PAGE)}>{t.common.cancel}</LinkButton>
      </div>
    </section>
  );
}

/** Both services write in the same tables: the keys that do not tell who sends. */
function SenderKeys({
  transactions,
  other,
  value,
  onChange,
}: {
  transactions: WebhookCopied[];
  /** The service that is copied. */
  other: string;
  value: boolean;
  onChange: (value: boolean) => void;
}) {
  const texts = t.webhooks.copies;
  const { fixed, left } = looseSteps(transactions);
  if (!fixed.length && !left.length) return null;
  const made = newFields(fixed, named);
  return (
    <section className="banner warm webhook-copies" aria-label={texts.mixed}>
      <div className="stack tight">
        <strong>{texts.mixed}</strong>
        <p>{texts.overwrites}</p>
        <Steps steps={fixed} />
        {fixed.length > 0 && (
          <Checkbox
            label={texts.addSender}
            help={
              made.map(({ table, field }) => texts.newField(field, table)).join(" ") ||
              texts.knownField
            }
            checked={value}
            onChange={onChange}
          />
        )}
        {left.length > 0 && (
          <>
            <p>{texts.byHand}</p>
            <Steps steps={left} />
          </>
        )}
        <p>{texts.otherToo(other)}</p>
      </div>
    </section>
  );
}

function Steps({ steps }: { steps: LooseStep[] }): ReactNode {
  if (!steps.length) return null;
  return (
    <ul>
      {steps.map(({ method, step, table, key }) => (
        <li key={`${method} ${step}`}>
          <code>{method}</code>
          {t.common.colon}
          {t.webhooks.copies.key(named(table), list(key.map(named)))}
        </li>
      ))}
    </ul>
  );
}

/** The service is made with what the other one has. */
export function useCopy(onSaved: () => void, onDone: (service: { id: string }) => void) {
  const { perform } = useTenant();
  return useServiceCopy(
    ({ name, source, value }: { name: string; source: unknown; value: Accepted }) => {
      const { offer, sender, withTransactions, withSender } = value;
      return perform<{ id: string }>(offer.copy, "POST", "/webhooks/copies", {
        name,
        sender,
        source,
        from: offer.id,
        version: offer.version,
        with_transactions: withTransactions,
        with_sender: withTransactions ? senderAnswer(offer.transactions, withSender) : null,
      });
    },
    { onSaved, onDone },
  );
}

/** What a service still waits for, for who can do it. */
export function WaitingTransactions({ waiting: { id, name, offer } }: { waiting: WebhookWaiting }) {
  const texts = t.webhooks.copies;
  const { perform } = useTenant();
  const [withSender, setWithSender] = useState(true);
  const copy = useServiceCopy<void, void>(
    () =>
      perform(offer.copy, "POST", `/webhooks/services/${id}/transactions`, {
        version: offer.version,
        with_sender: senderAnswer(offer.transactions, withSender),
      }),
    {},
  );
  return (
    <section className="stack tight webhook-copies" aria-label={texts.waiting(offer.name)}>
      <div className="banner info">
        <div className="stack tight">
          <strong>{texts.waiting(offer.name)}</strong>
          <p>{texts.waitingHelp(name)}</p>
          <ul>
            {offer.transactions.map(({ method, module_names: module }) => (
              <li key={method}>
                <code>{method}</code> ({named(module)})
              </li>
            ))}
          </ul>
        </div>
      </div>
      {offer.comparison && (
        <>
          <h3>{texts.changes(offer.name)}</h3>
          <ChangeList comparison={offer.comparison} />
          <p>{texts.reviewed}</p>
        </>
      )}
      <SenderKeys
        transactions={offer.transactions}
        other={offer.name}
        value={withSender}
        onChange={setWithSender}
      />
      <ErrorNote error={copy.error} />
      <div className="row">
        <Button
          primary
          idle={offer.copy.off !== null}
          busy={copy.isPending}
          onClick={() => copy.mutate()}
        >
          {ownName(offer.copy.names)}
        </Button>
        {offer.copy.off && <span>{textOf(offer.copy.off as Reason)}</span>}
      </div>
    </section>
  );
}
