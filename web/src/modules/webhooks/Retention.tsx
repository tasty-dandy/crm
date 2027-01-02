/** How long the messages are kept as they came, and what is done then. There is always an end. */
import { useRef, useState } from "react";
import { ApiError } from "../../api/error.ts";
import type { MessagesTouched } from "../../api/types/MessagesTouched.ts";
import type { MessageEnd } from "../../api/types/MessageEnd.ts";
import type { WebhookAbove } from "../../api/types/WebhookAbove.ts";
import type { WebhookLimit } from "../../api/types/WebhookLimit.ts";
import { useAction } from "../../api/useAction.ts";
import { Touched } from "../../core/Touched.tsx";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { problemOf } from "../../i18n/messages.ts";
import { ownName } from "../../i18n/names.ts";
import { Button, Dialog, ErrorNote, Select, TextInput, useUnsavedChanges } from "../../ui/controls.tsx";
import { useTyped } from "../../ui/typing.ts";
import { useRefreshWebhooks } from "./queries.ts";
import { type Draft, daysOf } from "./retention.ts";

/** Among the settings of a service. */
export function RetentionFields({
  value: { days, action },
  onChange,
  max,
  error,
}: {
  value: Draft;
  onChange: (value: Draft) => void;
  /** The most that the company allows. */
  max: number | null;
  error: unknown;
}) {
  const texts = t.webhooks.retention;
  return (
    <section className="stack tight" aria-label={texts.title}>
      <h3>{texts.title}</h3>
      <div className="webhook-pair">
        <TextInput
          type="number"
          inputMode="numeric"
          required
          label={texts.after}
          help={max === null ? undefined : texts.atMost(max)}
          value={days}
          onChange={(days) => onChange({ days, action })}
          error={problemOf(error, "retention")}
        />
        <Select
          label={texts.what}
          value={action}
          onChange={(action) => onChange({ days, action: action as MessageEnd })}
          options={(["anonymise", "erase"] as const).map((value) => ({
            value,
            label: texts.actions[value],
          }))}
        />
      </div>
      <p className="muted">{texts.help[action]}</p>
    </section>
  );
}

/** What a service asked for would do to the messages already received: someone says so again. */
export function RetentionConfirm({
  messages,
  busy,
  onConfirm,
  onClose,
}: {
  messages: MessagesTouched;
  busy: boolean;
  onConfirm: () => void;
  onClose: () => void;
}) {
  const texts = t.webhooks.retention;
  return (
    <Dialog title={texts.confirm} onClose={onClose}>
      <Touched messages={messages} />
      <div className="row">
        <Button onClick={onClose}>{t.common.cancel}</Button>
        <Button primary busy={busy} onClick={onConfirm}>
          {texts.save}
        </Button>
      </div>
    </Dialog>
  );
}

interface Above {
  services: WebhookAbove[];
  /** `null` in a copy: it is said once the change goes to the production. */
  messages: MessagesTouched | null;
}

/** The longest that the company lets its services keep their messages. */
export function Maximum({ limit: { max_days: now, save: action } }: { limit: WebhookLimit }) {
  const texts = t.webhooks.retention;
  const { perform } = useTenant();
  const refresh = useRefreshWebhooks();
  const [above, setAbove] = useState<Above | null>(null);
  const saved = now === null ? "" : String(now);
  const { draft: value, setTyped, sends, keeps } = useTyped(saved);
  const changed = value.trim() !== saved;
  const toSave = useRef<HTMLFormElement>(null);
  const unsaved = useUnsavedChanges(changed, toSave);
  const save = useAction({
    mutationFn: (confirmed: boolean) => {
      sends(value);
      return perform<WebhookLimit>(action, "PUT", "/webhooks/retention", {
        max_days: daysOf(value),
        confirmed,
      });
    },
    onSuccess: async () => {
      unsaved.kept();
      await refresh();
      keeps();
      setAbove(null);
    },
    onError: (error) => {
      const reason = error instanceof ApiError ? error.reason : null;
      setAbove(reason?.reason === "retention_above" ? reason : null);
    },
  });
  const problem = above ? null : problemOf(save.error, "max_days");
  return (
    <form
      ref={toSave}
      className="card stack tight"
      onSubmit={(event) => {
        event.preventDefault();
        if (changed) save.mutate(false);
      }}
    >
      <div className="webhook-address">
        <TextInput
          type="number"
          inputMode="numeric"
          optional
          label={texts.maximum}
          value={value}
          onChange={(next) => {
            setTyped(next);
            if (!save.isPending) save.reset();
          }}
          error={problem}
        />
        <Button type="submit" writes idle={!changed || action.off !== null} busy={save.isPending && !above}>
          {ownName(action.names)}
        </Button>
      </div>
      <p className="muted">{texts.maximumHelp}</p>
      {save.isSuccess && !changed && <output className="muted">{texts.saved}</output>}
      {!above && !problem && <ErrorNote error={save.error} />}
      {above && (
        <Dialog title={texts.above} onClose={() => setAbove(null)}>
          <p>{texts.aboveHelp(texts.days(daysOf(value) ?? 0))}</p>
          <ul className="steps">
            {above.services.map(({ id, name, days }) => (
              <li key={id}>{texts.aboveOne(name, texts.days(days))}</li>
            ))}
          </ul>
          {above.messages ? <Touched messages={above.messages} /> : <p>{texts.later}</p>}
          <div className="row">
            <Button onClick={() => setAbove(null)}>{t.common.cancel}</Button>
            <Button primary busy={save.isPending} onClick={() => save.mutate(true)}>
              {texts.reduce}
            </Button>
          </div>
        </Dialog>
      )}
      {unsaved.dialog}
    </form>
  );
}
