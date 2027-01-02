/** What causes an arrow that someone just drew between two steps. */
import { type FormEvent, useState } from "react";
import type { WorkflowDelayUnit } from "../../api/types/WorkflowDelayUnit.ts";
import { t } from "../../i18n/index.ts";
import { Button, Checkbox, Dialog, Radios, Select, TextInput } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { Tree } from "../../ui/Tree.tsx";
import { canExpire, type DraftDelay, type DraftStep } from "./draft.ts";
import { type ArrivalChoice, arrivalsLike, arrivalTree, openAtFirst } from "./eventTree.ts";

const UNITS = ["minute", "hour", "day"] as const satisfies WorkflowDelayUnit[];

/** What someone chose. One of them at least is there. */
export interface Link {
  /** Key of something that can arrive. */
  event: string | null;
  expiration: DraftDelay | null;
  /** People can do it too, from the record. */
  button: boolean;
}

export function LinkDialog({
  from,
  to,
  nameOf,
  choices,
  isButton,
  onLink,
  onCreate,
  onClose,
}: {
  from: DraftStep;
  /** `id` of a step. */
  to: number;
  nameOf: (step: number | null) => string;
  /** All that can arrive, and what already does. */
  choices: ArrivalChoice[];
  /** Whether one of them is a button. */
  isButton: (key: string) => boolean;
  onLink: (link: Link) => void;
  /** Leaves to make an event of the company, with this name. */
  onCreate: (name: string, button: boolean) => void;
  onClose: () => void;
}) {
  const texts = t.workflows.schema;
  const expires = canExpire(from, to);
  const [by, setBy] = useState<"event" | "expiration">("event");
  const [event, setEvent] = useState<ArrivalChoice | null>(null);
  const [search, setSearch] = useState("");
  const roots = arrivalTree(choices);
  const [ticked, setTicked] = useState(false);
  const [amount, setAmount] = useState("1");
  const [unit, setUnit] = useState<WorkflowDelayUnit>("day");
  const [asked, setAsked] = useState(false);
  const delay = Number(amount);
  const isDelay = Number.isInteger(delay) && delay > 0;
  // A button that is there already is not doubled.
  const already = by === "event" && event !== null && isButton(event.key);
  const button = ticked && !already;
  const isMissing = by === "event" && !event && !button;
  const submit = (sent: FormEvent) => {
    sent.preventDefault();
    setAsked(true);
    if (isMissing || (by === "expiration" && !isDelay)) return;
    onLink({
      event: by === "event" ? (event?.key ?? null) : null,
      expiration: by === "expiration" ? { amount: delay, unit } : null,
      button,
    });
  };
  return (
    <Dialog title={texts.link(nameOf(from.id), nameOf(to))} onClose={onClose}>
      <form className="stack" noValidate onSubmit={submit}>
        {expires && (
          <Radios
            label={texts.cause}
            value={by}
            onChange={setBy}
            options={[
              { value: "event", label: texts.anEvent },
              { value: "expiration", label: t.workflows.expiration.line },
            ]}
          />
        )}
        {by === "event" && (
          <div className="stack tight">
            <Tree
              label={texts.choose}
              searchLabel={t.workflows.arriving.search}
              search={search}
              onSearch={setSearch}
              roots={roots}
              keyOf={({ key }) => key}
              labelOf={({ label }) => label}
              detailOf={({ choice }) => choice?.detail ?? ""}
              childrenOf={({ inside }) => inside}
              aboveOf={({ above }) => above}
              find={(search) => arrivalsLike(roots, search)}
              toldOf={(count) => (count > 0 ? "" : t.workflows.arriving.missing)}
              startsOpen={openAtFirst(roots)}
              chosen={event?.key ?? null}
              // Chosen again, it is not any more: a button may be enough.
              onChoose={({ choice }) => setEvent(choice?.key === event?.key ? null : choice)}
              canChoose={({ choice }) => choice !== null}
              isFolder={({ choice }) => choice === null}
            />
            {/* The search may hide it. */}
            <output>{event && texts.chosen(event.label)}</output>
            {asked && isMissing && (
              <span role="alert" className="error">
                {texts.nothing}
              </span>
            )}
            <div>
              <Button onClick={() => onCreate(search.trim(), button)}>
                <Icon name="plus" size={16} />{" "}
                {search.trim() ? t.workflows.arriving.create(search.trim()) : texts.create}
              </Button>
            </div>
          </div>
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
        <Checkbox
          label={texts.byButton}
          checked={already || ticked}
          disabled={already}
          onChange={setTicked}
          help={already ? texts.already : texts.byButtonHelp(nameOf(to))}
        />
        <div className="row">
          <Button type="submit" primary>
            {texts.submit}
          </Button>
          <Button onClick={onClose}>{t.common.cancel}</Button>
        </div>
      </form>
    </Dialog>
  );
}
