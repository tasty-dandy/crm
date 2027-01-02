/** What causes an arrow that someone just drew between two steps. */
import { type FormEvent, useState } from "react";
import type { WorkflowDelayUnit } from "../../api/types/WorkflowDelayUnit.ts";
import { t } from "../../i18n/index.ts";
import { Button, Dialog, Labeled, Radios, Select, TextInput } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { TreeSelect } from "../../ui/TreeSelect.tsx";
import { GuardChoice } from "../guards/GuardChoice.tsx";
import {
  canExpire,
  type DraftDelay,
  type DraftStep,
  eventLike,
  type Guarded,
  unguardedWay,
} from "./draft.ts";
import { type ArrivalChoice, arrivalsLike, arrivalTree, openAtFirst } from "./eventTree.ts";

const UNITS = ["minute", "hour", "day"] as const satisfies WorkflowDelayUnit[];

/** What someone chose: one of them. */
export interface Link {
  /** Key of something that can arrive. */
  event: string | null;
  expiration: DraftDelay | null;
  /** When the event already leads somewhere: what tells the two arrows apart. */
  guard?: LinkGuard;
}

export interface LinkGuard {
  key: string | null;
  which: Guarded;
}

export function LinkDialog({
  from,
  to,
  nameOf,
  choices,
  guards,
  onLink,
  onLeave,
  onCreate,
  onClose,
}: {
  from: DraftStep;
  /** `id` of a step. */
  to: number;
  nameOf: (step: number | null) => string;
  /** All that can arrive, and what already does. */
  choices: ArrivalChoice[];
  guards: Pick<Parameters<typeof GuardChoice>[0], "guards" | "trip" | "also">;
  onLink: (link: Link) => void;
  /** Goes to the page of a guard, that comes back to this arrow. */
  onLeave: (path: string, link: Link) => void;
  /** Leaves to make an event of the company, with this name. */
  onCreate: (name: string) => void;
  onClose: () => void;
}) {
  const texts = t.workflows.schema;
  const expires = canExpire(from, to);
  const [by, setBy] = useState<"event" | "expiration">("event");
  const [event, setEvent] = useState<ArrivalChoice | null>(null);
  const [search, setSearch] = useState("");
  const roots = arrivalTree(choices);
  const [amount, setAmount] = useState("1");
  const [unit, setUnit] = useState<WorkflowDelayUnit>("day");
  const [asked, setAsked] = useState(false);
  const delay = Number(amount);
  const isDelay = Number.isInteger(delay) && delay > 0;
  const isMissing = by === "event" && !event;
  const [guard, setGuard] = useState<string | null>(null);
  const [which, setWhich] = useState<Guarded>("new");
  const same = event && by === "event" ? eventLike(from, { by: "event", event: event.key }) : undefined;
  const there = same && unguardedWay(same);
  const link: Link = {
    event: by === "event" ? (event?.key ?? null) : null,
    expiration: by === "expiration" ? { amount: delay, unit } : null,
    ...(there && { guard: { key: guard, which } }),
  };
  const submit = (sent: FormEvent) => {
    sent.preventDefault();
    setAsked(true);
    if (isMissing || (by === "expiration" && !isDelay) || (there && !guard)) return;
    onLink(link);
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
          <TreeSelect
            label={texts.choose}
            searchLabel={t.workflows.arriving.search}
            shown={event?.label ?? ""}
            error={asked && isMissing ? texts.nothing : null}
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
            onChoose={({ choice }) => setEvent(choice)}
            canChoose={({ choice }) => choice !== null}
            isFolder={({ choice }) => choice === null}
            foot={
              <button type="button" className="link" onClick={() => onCreate(search.trim())}>
                <Icon name="plus" size={16} />{" "}
                {search.trim() ? t.workflows.arriving.create(search.trim()) : texts.create}
              </button>
            }
          />
        )}
        {there && (
          <>
            <p>{texts.twice(event!.label, nameOf(there.to))}</p>
            <Radios
              label={texts.guarded}
              value={which}
              onChange={setWhich}
              options={[
                { value: "new", label: texts.newArrow(nameOf(to)) },
                { value: "there", label: texts.arrowThere(nameOf(there.to)) },
              ]}
            />
            <Labeled
              label={t.workflows.cases.condition}
              error={asked && !guard ? texts.guardMissing : null}
              help={texts.otherwiseTo(nameOf(which === "new" ? there.to : to))}
            >
              {(attributes) => (
                <div className="guard-field">
                  <GuardChoice
                    {...guards}
                    control={{ ...attributes, "aria-labelledby": "" }}
                    value={guard ?? undefined}
                    none={t.workflows.cases.chooseGuard}
                    onChange={setGuard}
                    onLeave={(path) => onLeave(path, link)}
                  />
                </div>
              )}
            </Labeled>
          </>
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
            {texts.submit}
          </Button>
          <Button onClick={onClose}>{t.common.cancel}</Button>
        </div>
      </form>
    </Dialog>
  );
}
