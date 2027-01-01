import { useState } from "react";
import type { ReceiverView } from "../../api/types/ReceiverView.ts";
import type { WebhookProof } from "../../api/types/WebhookProof.ts";
import type { WebhookSecretInput } from "../../api/types/WebhookSecretInput.ts";
import type { WebhookServiceView } from "../../api/types/WebhookServiceView.ts";
import { useAction } from "../../api/useAction.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { problemOf } from "../../i18n/messages.ts";
import { Button, Dialog, ErrorNote, LoadFailure, Loading, PasswordInput } from "../../ui/controls.tsx";
import { CopyField } from "../../ui/CopyField.tsx";
import { dayOf, moment, timeOf } from "../../ui/format.ts";
import { useReceiver } from "./queries.ts";

/**
 * What only this environment has of a service: its address, its secret, and what was refused.
 * It is no setting: it changes at once, even where the settings are locked.
 */
export function Receiver({ service: { id, proof } }: { service: WebhookServiceView }) {
  const texts = t.webhooks;
  const { data, error, refetch } = useReceiver(id);
  const [giving, setGiving] = useState(false);
  if (!data) {
    return error ? <LoadFailure error={error} retry={() => void refetch()} /> : <Loading />;
  }
  const known = data.secret_at !== null && data.secret_for === proof.kind;
  return (
    <section className="stack tight webhook-receiver" aria-label={texts.here}>
      <h3>{texts.here}</h3>
      <p className="banner">{data.copy ? texts.inCopy : texts.inProduction}</p>
      <CopyField
        label={texts.receivingAddress}
        value={`${window.location.origin}/api/incoming/webhooks/${data.token}`}
      />
      <div className="row apart">
        <div className="lines">
          <strong>{texts.secrets[proof.kind]}</strong>
          <span className="muted">
            {known ? texts.savedOn[proof.kind](dayOf(data.secret_at!)) : texts.noSecret[proof.kind]}
          </span>
        </div>
        <Button onClick={() => setGiving(true)}>{known ? texts.replace : texts.giving[proof.kind]}</Button>
      </div>
      {!known && (
        <p className="banner warm">
          {data.secret_at ? texts.secretForOther : texts.refusedWithoutSecret}
        </p>
      )}
      <RefusedNote refused={data.refused} />
      {giving && <SecretDialog {...{ id, proof, known }} onClose={() => setGiving(false)} />}
    </section>
  );
}

function RefusedNote({ refused }: Pick<ReceiverView, "refused">) {
  const texts = t.webhooks;
  const { today, lately, last_at, last_reason } = refused;
  if (!lately || !last_at) return null;
  const reasons: Partial<Record<string, string>> = texts.refusals;
  const why = (last_reason && reasons[last_reason]) ?? null;
  const told = today > 0 ? texts.refusedToday(today, timeOf(last_at)) : texts.refusedLately(lately, moment(last_at));
  return (
    <output className="banner warm">
      <span>{texts.refusedBecause(told, why)}</span>
    </output>
  );
}

function SecretDialog({
  id,
  proof: { kind },
  known,
  onClose,
}: {
  id: string;
  proof: WebhookProof;
  known: boolean;
  onClose: () => void;
}) {
  const texts = t.webhooks;
  const { api } = useTenant();
  const { refetch } = useReceiver(id);
  const [secret, setSecret] = useState("");
  const give = useAction({
    mutationFn: (input: WebhookSecretInput) =>
      api<void>("PUT", `/webhooks/services/${id}/secret`, input),
    onSuccess: () => refetch(),
    onDone: onClose,
  });
  const problem = problemOf(give.error, "secret");
  return (
    <Dialog title={known ? texts.replacing[kind] : texts.giving[kind]} onClose={onClose}>
      <form
        className="stack"
        onSubmit={(event) => {
          event.preventDefault();
          give.mutate({ secret });
        }}
      >
        {known && <p>{texts.replaces}</p>}
        <PasswordInput
          label={texts.secrets[kind]}
          help={texts.secretHelp}
          error={problem}
          required
          // oxlint-disable-next-line jsx-a11y/no-autofocus
          autoFocus
          autoComplete="new-password"
          spellCheck={false}
          value={secret}
          onChange={setSecret}
        />
        {!problem && <ErrorNote error={give.error} />}
        <div className="row">
          <Button onClick={onClose}>{t.common.cancel}</Button>
          <Button type="submit" primary busy={give.isPending}>
            {t.common.save}
          </Button>
        </div>
      </form>
    </Dialog>
  );
}
