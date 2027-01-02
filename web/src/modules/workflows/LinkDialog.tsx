/** What causes an arrow that someone just drew between two steps. */
import { type FormEvent, useState } from "react";
import type { Labels } from "../../api/types/Labels.ts";
import type { WorkflowDelayUnit } from "../../api/types/WorkflowDelayUnit.ts";
import { languagesOf } from "../../core/languages.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { Button, Dialog, Radios, Select, TextInput } from "../../ui/controls.tsx";
import { type Cause, causesOf, type DraftStep } from "./draft.ts";
import { happensText, type Known } from "./words.ts";

const UNITS = ["minute", "hour", "day"] as const satisfies WorkflowDelayUnit[];

/** In the place of an event. No event has this name. */
const CREATE = "+";

export function LinkDialog({
  from,
  to,
  known,
  nameOf,
  onLink,
  others,
  onOther,
  onCreate,
  onClose,
}: {
  from: DraftStep;
  /** `id` of a step. */
  to: number;
  known: Known;
  nameOf: (step: number | null) => string;
  onLink: (cause: Cause) => void;
  /** All that can happen and is not at the step yet. */
  others: { key: string; label: string; group: string }[];
  onOther: (key: string) => void;
  /** Leaves to make an event of the company. */
  onCreate: () => void;
  onClose: () => void;
}) {
  const texts = t.workflows.schema;
  const { tenant } = useTenant();
  const [language] = languagesOf(tenant);
  const { events, expires } = causesOf(from, to);
  const [by, setBy] = useState<string>(events[0] ? String(events[0].id) : "button");
  const [other, setOther] = useState("");
  const [text, setText] = useState("");
  const [amount, setAmount] = useState("1");
  const [unit, setUnit] = useState<WorkflowDelayUnit>("day");
  const [asked, setAsked] = useState(false);
  const delay = Number(amount);
  const isDelay = Number.isInteger(delay) && delay > 0;
  const submit = (event: FormEvent) => {
    event.preventDefault();
    setAsked(true);
    if (by === "other") {
      if (other === CREATE) onCreate();
      else if (other) onOther(other);
      return;
    }
    if (by === "button") {
      const button: Labels = { [language]: text.trim() };
      if (text.trim()) onLink({ by, button });
      return;
    }
    if (by === "expiration") {
      if (isDelay) onLink({ by, after: { amount: delay, unit } });
      return;
    }
    onLink({ by: "event", event: Number(by) });
  };
  return (
    <Dialog title={texts.link(nameOf(from.id), nameOf(to))} onClose={onClose}>
      <form className="stack" noValidate onSubmit={submit}>
        <Radios
          label={texts.cause}
          value={by}
          onChange={setBy}
          options={[
            ...events.map((event) => ({
              value: String(event.id),
              label: texts.there(happensText(known, event)),
            })),
            { value: "button", label: texts.newButton },
            { value: "other", label: texts.otherEvent },
            ...(expires ? [{ value: "expiration", label: t.workflows.expiration.line }] : []),
          ]}
        />
        {by === "other" && (
          <Select
            label={texts.choose}
            value={other}
            onChange={setOther}
            options={[
              { value: "", label: t.objects.choose },
              ...others.map(({ key, label, group }) => ({ value: key, label, group })),
              { value: CREATE, label: `+ ${texts.create}`, group: t.workflows.ofCompany },
            ]}
            error={asked && !other ? t.reasons.required : null}
          />
        )}
        {by === "button" && (
          <TextInput
            label={t.workflows.buttonName}
            value={text}
            onChange={setText}
            error={asked && !text.trim() ? t.reasons.required : null}
          />
        )}
        {by === "expiration" && (
          <div className="row">
            <TextInput
              label={t.workflows.expiration.after}
              inputMode="numeric"
              value={amount}
              onChange={setAmount}
              error={asked && !isDelay ? t.reasons.required : null}
            />
            <Select
              label={t.workflows.expiration.unit}
              value={unit}
              onChange={(value) => setUnit(value as WorkflowDelayUnit)}
              options={UNITS.map((one) => ({ value: one, label: t.workflows.expiration.units[one] }))}
            />
          </div>
        )}
        <div className="row">
          <Button type="submit" primary>
            {by === "other" && other === CREATE ? texts.create : texts.submit}
          </Button>
          <Button onClick={onClose}>{t.common.cancel}</Button>
        </div>
      </form>
    </Dialog>
  );
}
