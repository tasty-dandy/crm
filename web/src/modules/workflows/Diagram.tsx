import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import {
  aloneIn,
  type DraftAction,
  type DraftStep,
  expires,
  inTime,
  MOMENTS,
  type Subject,
  type WorkflowDraft,
} from "./draft.ts";
import { afterText, caseText, guardText, happensText, type Known, startText } from "./words.ts";

/** The steps from top to bottom, each with what can happen there and where it leads. */
export function Diagram({
  draft,
  known,
  subject,
  unsent,
  textOf,
  onOpen,
}: {
  draft: WorkflowDraft;
  known: Known;
  /** Names of the events that nothing sends yet. */
  unsent: Set<string>;
  textOf: (action: DraftAction) => string;
  subject: Subject;
  onOpen: (subject: Subject) => void;
}) {
  const { starts, steps } = draft;
  const nameOf = (id: number | null) => {
    const step = steps.find((one) => one.id === id);
    return step ? named(step.labels) || t.workflows.unnamed : t.workflows.toChoose;
  };
  const alone = aloneIn(draft);
  return (
    <ol className="workflow-diagram" aria-label={t.workflows.steps}>
      <li>
        <button
          type="button"
          className="workflow-start"
          aria-pressed={subject.type === "workflow"}
          onClick={() => onOpen({ type: "workflow" })}
        >
          {starts.map((start) => (
            <span key={start.id}>{t.workflows.start(startText(known, start))}</span>
          ))}
        </button>
      </li>
      {steps.map((step) => (
        <li key={step.id} className="workflow-card">
          <button
            type="button"
            className="workflow-step"
            aria-pressed={"step" in subject && subject.type !== "event" && subject.type !== "expiration" && subject.step === step.id}
            onClick={() => onOpen({ type: "step", step: step.id })}
          >
            <strong>{nameOf(step.id)}</strong>
            {expires(step) && (
              <span>
                <span className="chip to-change">
                  {t.workflows.expiration.badge(step.expiration.amount!, step.expiration.unit)}
                </span>
              </span>
            )}
            {step.normal.amount !== null && (
              <span className="muted">
                {t.workflows.normal.badge(step.normal.amount, step.normal.unit)}
              </span>
            )}
            {step.fields.length > 0 && (
              <span className="muted">{t.workflows.fieldCount(step.fields.length)}</span>
            )}
            {MOMENTS.map(
              (moment) =>
                step.actions[moment].length > 0 && (
                  <span key={moment} className="workflow-does">
                    <span className="muted">{t.workflows.shortMoments[moment]}</span>
                    {inTime(step.actions[moment]).map((action, rank) =>
                      moment === "during" ? (
                        <span key={action.id}>
                          <strong>{afterText(action)}</strong> · {textOf(action)}
                          {action.guard !== null && (
                            <span className="muted">
                              {" "}
                              · {t.workflows.timed.onlyIf(guardText(known, action.guard))}
                            </span>
                          )}
                        </span>
                      ) : (
                        <span key={action.id}>
                          {rank + 1}. {textOf(action)}
                        </span>
                      ),
                    )}
                  </span>
                ),
            )}
          </button>
          {alone.has(step.id) && <p className="workflow-missing">{t.workflows.alone}</p>}
          <Events
            step={step}
            known={known}
            subject={subject}
            unsent={unsent}
            nameOf={nameOf}
            onOpen={onOpen}
          />
        </li>
      ))}
    </ol>
  );
}

function Events({
  step,
  known,
  subject,
  unsent,
  nameOf,
  onOpen,
}: {
  step: DraftStep;
  known: Known;
  subject: Subject;
  unsent: Set<string>;
  nameOf: (id: number | null) => string;
  onOpen: (subject: Subject) => void;
}) {
  const texts = t.workflows;
  if (step.events.length === 0 && !expires(step)) return <p className="workflow-end muted">{texts.isEnd}</p>;
  return (
    <ul className="workflow-events" aria-label={texts.canHappenAt(nameOf(step.id))}>
      {step.events.map((event) => (
        <li key={event.id}>
          <button
            type="button"
            aria-pressed={
              subject.type === "event" && subject.step === step.id && subject.event === event.id
            }
            onClick={() => onOpen({ type: "event", step: step.id, event: event.id })}
          >
            <span className="workflow-happens">
              {happensText(known, event)}
              {unsent.has(event.event) && (
                <>
                  {" "}
                  <span className="workflow-missing">{texts.arriving.unsentShort}</span>
                </>
              )}
            </span>{" "}
            <span className="workflow-leads">
              {event.cases.map((one) => (
                <span key={one.id} className="workflow-lead">
                  <span className="muted">{caseText(known, event, one)}</span>{" "}
                  <strong>{texts.cases.leadsTo(nameOf(one.to))}</strong>{" "}
                </span>
              ))}
            </span>
          </button>
          {(event.cases.length === 0 || event.cases.some(({ to }) => to === null)) && (
            <p className="workflow-missing">{texts.nowhere}</p>
          )}
        </li>
      ))}
      {expires(step) && (
        <li>
          <button type="button" onClick={() => onOpen({ type: "step", step: step.id })}>
            <span className="workflow-happens">{texts.expiration.line}</span>{" "}
            <span className="workflow-leads">
              <span className="workflow-lead">
                <span className="muted">{texts.cases.always}</span>{" "}
                <strong>{texts.cases.leadsTo(nameOf(step.expiration.to))}</strong>
              </span>
            </span>
          </button>
          {step.expiration.to === null && <p className="workflow-missing">{texts.nowhere}</p>}
        </li>
      )}
    </ul>
  );
}
