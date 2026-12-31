import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { Icon } from "../../ui/Icon.tsx";
import type { DraftAction, DraftStep, Subject, WorkflowDraft } from "./draft.ts";
import { type Known, startText, wayText } from "./words.ts";

/** The steps from top to bottom, each with what makes a record leave it. */
export function Diagram({
  draft,
  known,
  subject,
  textOf,
  onOpen,
}: {
  draft: WorkflowDraft;
  known: Known;
  textOf: (action: DraftAction) => string;
  subject: Subject;
  onOpen: (subject: Subject) => void;
}) {
  const { starts, steps } = draft;
  const nameOf = (id: number | null) => {
    const step = steps.find((one) => one.id === id);
    return step ? named(step.labels) || t.workflows.unnamed : t.workflows.toChoose;
  };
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
        <span className="workflow-line" />
      </li>
      {steps.map((step, place) => (
        <li key={step.id}>
          <button
            type="button"
            className="workflow-step"
            aria-pressed={"step" in subject && subject.type !== "way" && subject.step === step.id}
            onClick={() => onOpen({ type: "step", step: step.id })}
          >
            <strong>{nameOf(step.id)}</strong>
            {step.fields.length > 0 && (
              <span className="muted">{t.workflows.fieldCount(step.fields.length)}</span>
            )}
            {(["enter", "exit"] as const).map(
              (moment) =>
                step.actions[moment].length > 0 && (
                  <span key={moment} className="workflow-does">
                    <span className="muted">{t.workflows.shortMoments[moment]}</span>
                    {step.actions[moment].map((action, rank) => (
                      <span key={action.id}>
                        {rank + 1}. {textOf(action)}
                      </span>
                    ))}
                  </span>
                ),
            )}
          </button>
          <Ways
            step={step}
            known={known}
            next={steps[place + 1]?.id ?? null}
            subject={subject}
            nameOf={nameOf}
            onOpen={onOpen}
          />
        </li>
      ))}
    </ol>
  );
}

function Ways({
  step,
  known,
  next,
  subject,
  nameOf,
  onOpen,
}: {
  step: DraftStep;
  known: Known;
  /** The step just below. */
  next: number | null;
  subject: Subject;
  nameOf: (id: number | null) => string;
  onOpen: (subject: Subject) => void;
}) {
  if (step.ways.length === 0) return next === null ? null : <span className="workflow-gap" />;
  return (
    <ul className="workflow-ways">
      {step.ways.map((way) => (
        <li key={way.id}>
          <button
            type="button"
            aria-pressed={
              subject.type === "way" && subject.step === step.id && subject.way === way.id
            }
            onClick={() => onOpen({ type: "way", step: step.id, way: way.id })}
          >
            {wayText(known, way)}
            {way.to === next && next !== null ? (
              <Icon name="down" size={16} />
            ) : (
              <span className="muted"> {t.workflows.goesElsewhere(nameOf(way.to))}</span>
            )}
          </button>
        </li>
      ))}
    </ul>
  );
}
