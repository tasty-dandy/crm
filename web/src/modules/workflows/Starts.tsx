import { useId } from "react";
import type { GuardDetail } from "../../api/types/GuardDetail.ts";
import type { WidgetObject } from "../../api/types/WidgetObject.ts";
import type { WorkflowEvent } from "../../api/types/WorkflowEvent.ts";
import { t } from "../../i18n/index.ts";
import { Button, Labeled, Select, TextInput } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import type { Known as Values } from "../guards/definition.ts";
import { GuardChoice } from "../guards/GuardChoice.tsx";
import type { RoundTrip } from "../guards/roundTrip.ts";
import { canChange, changeParts } from "./change.ts";
import { type DraftStart, newStart } from "./draft.ts";
import { guardSubjects, isOwn } from "./origins.ts";
import { Origins } from "./Origins.tsx";
import { eventChoices } from "./words.ts";

/** What starts a workflow: any of these. */
export function Starts({
  starts,
  events,
  object,
  objects,
  values,
  guards,
  trip,
  help = t.workflows.startsHelp,
  originsHelp = t.workflows.origins.help,
  optional = false,
  problem,
  onChange,
  onLeave,
}: {
  starts: DraftStart[];
  /** Those that it can wait for. */
  events: WorkflowEvent[];
  /** Type of record that follows the workflow. */
  object: string;
  objects: WidgetObject[];
  values: Values;
  guards: GuardDetail[];
  trip: Omit<RoundTrip, "other">;
  help?: string;
  /** What happens from a record that no start names. */
  originsHelp?: string;
  /** It can have none. */
  optional?: boolean;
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
      {starts.map((start, place) => {
        const { id, event, change, guard, follows } = start;
        const at = `definition.starts[${place}]`;
        const fields = (
          <>
            <Select
              label={texts.event}
              value={event}
              error={problem(`${at}.event`)}
              options={[{ value: "", label: texts.chooseEvent }, ...eventChoices(events, event)]}
              onChange={(event) =>
                set(id, {
                  event,
                  change: canChange(event, object) ? change : null,
                  follows: isOwn(event) ? follows : {},
                })
              }
            />
            {canChange(event, object) &&
              changeParts(values, object, change).map((part) => {
                const common = {
                  label: part.label,
                  help: part.help,
                  error: problem(`${at}.change.${part.key}`),
                  value: part.value,
                  onChange: (value: string) => set(id, { change: part.after(value) }),
                };
                return part.type === "choice" ? (
                  <Select
                    key={part.key}
                    {...common}
                    options={[{ value: "", label: "" }, ...part.choices]}
                  />
                ) : (
                  <TextInput
                    key={part.key}
                    {...common}
                    type={part.type}
                    step={part.type === "number" ? "any" : undefined}
                    max={part.type === "date" ? "9999-12-31" : undefined}
                    autoComplete="off"
                  />
                );
              })}
            {isOwn(event) && (
              <Origins
                follows={follows}
                object={object}
                objects={objects}
                help={originsHelp}
                problem={(from) => problem(`${at}.follows.${from}`)}
                onChange={(follows) => set(id, { follows })}
              />
            )}
            <Labeled label={texts.condition} error={problem(`${at}.guard`)}>
              {(attributes) => (
                <div className="workflow-guard">
                  <GuardChoice
                    control={{ ...attributes, "aria-labelledby": title }}
                    value={guard ?? undefined}
                    guards={guards}
                    none={texts.noCondition}
                    trip={trip}
                    also={guardSubjects([start], events, objects, object)}
                    onChange={(guard) => set(id, { guard })}
                    onLeave={(path) => onLeave(path, id)}
                  />
                </div>
              )}
            </Labeled>
          </>
        );
        return starts.length === 1 && !optional ? (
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
          <Icon name="plus" size={16} /> {starts.length === 0 ? t.automations.addStart : texts.addStart}
        </Button>
      </div>
      <p className="muted">{help}</p>
    </section>
  );
}
