import { useId } from "react";
import type { GuardDetail } from "../../api/types/GuardDetail.ts";
import type { WorkflowEvent } from "../../api/types/WorkflowEvent.ts";
import { t } from "../../i18n/index.ts";
import { Button, Labeled, Select } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { GuardChoice } from "../guards/GuardChoice.tsx";
import type { RoundTrip } from "../guards/roundTrip.ts";
import { type DraftStart, newStart } from "./draft.ts";
import { eventChoices } from "./words.ts";

/** What starts a workflow: any of these. */
export function Starts({
  starts,
  events,
  guards,
  trip,
  problem,
  onChange,
  onLeave,
}: {
  starts: DraftStart[];
  /** Those that it can wait for. */
  events: WorkflowEvent[];
  guards: GuardDetail[];
  trip: Omit<RoundTrip, "other">;
  /** Why the server refuses what is there. */
  problem: (field: string) => string | null;
  onChange: (starts: DraftStart[]) => void;
  /** Goes to the page of a guard, for this start. */
  onLeave: (path: string, start: number) => void;
}) {
  const texts = t.workflows;
  const title = useId();
  const set = (id: number, more: Partial<DraftStart>) =>
    onChange(starts.map((start) => (start.id === id ? { ...start, ...more } : start)));
  return (
    <section className="card stack" aria-labelledby={title}>
      <h2 id={title}>{texts.startsWhen}</h2>
      {starts.map(({ id, event, guard }, place) => {
        const at = `definition.starts[${place}]`;
        const fields = (
          <>
            <Select
              label={texts.event}
              value={event}
              error={problem(`${at}.event`)}
              options={[{ value: "", label: texts.chooseEvent }, ...eventChoices(events, event)]}
              onChange={(event) => set(id, { event })}
            />
            <Labeled label={texts.condition} error={problem(`${at}.guard`)}>
              {(attributes) => (
                <div className="workflow-guard">
                  <GuardChoice
                    control={{ ...attributes, "aria-labelledby": title }}
                    value={guard ?? undefined}
                    guards={guards}
                    none={texts.noCondition}
                    trip={trip}
                    onChange={(guard) => set(id, { guard })}
                    onLeave={(path) => onLeave(path, id)}
                  />
                </div>
              )}
            </Labeled>
          </>
        );
        return starts.length === 1 ? (
          <div key={id} className="stack tight">
            {fields}
          </div>
        ) : (
          <fieldset key={id} className="stack tight">
            <legend>{texts.startNumber(place + 1)}</legend>
            {fields}
            <div>
              <Button
                aria-label={t.common.removeThis(texts.startNumber(place + 1))}
                onClick={() => onChange(starts.filter((start) => start.id !== id))}
              >
                {texts.removeStart}
              </Button>
            </div>
          </fieldset>
        );
      })}
      {problem("definition.starts") && <p className="error">{problem("definition.starts")}</p>}
      <div>
        <Button onClick={() => onChange([...starts, newStart(starts)])}>
          <Icon name="plus" size={16} /> {texts.addStart}
        </Button>
      </div>
      <p className="muted">{texts.startsHelp}</p>
    </section>
  );
}
