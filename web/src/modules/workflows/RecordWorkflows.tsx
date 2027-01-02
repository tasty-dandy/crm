/** On the page of a record: the workflows that it follows, what makes it advance, and what the
 *  automations did. */
import { type RefObject, useEffect, useId, useRef, useState } from "react";
import type { Field } from "../../api/types/Field.ts";
import type { FollowedButton } from "../../api/types/FollowedButton.ts";
import type { FollowedStep } from "../../api/types/FollowedStep.ts";
import type { FollowedWorkflow } from "../../api/types/FollowedWorkflow.ts";
import type { ForcedWay } from "../../api/types/ForcedWay.ts";
import type { RecordToSettle } from "../../api/types/RecordToSettle.ts";
import type { ScreenAction } from "../../api/types/ScreenAction.ts";
import type { WorkflowFailure } from "../../api/types/WorkflowFailure.ts";
import { ApiError } from "../../api/error.ts";
import { useBlockTitle } from "../../core/block.ts";
import { t } from "../../i18n/index.ts";
import { messageOf, textOf } from "../../i18n/messages.ts";
import { named } from "../../i18n/names.ts";
import type { Reason } from "../../i18n/words.ts";
import {
  Button,
  ErrorNote,
  LoadFailure,
  Loading,
  useUnsavedChanges,
} from "../../ui/controls.tsx";
import { moment } from "../../ui/format.ts";
import { draftOf, inputOf, type RecordDraft } from "../records/form.ts";
import { type AnyRecord, propertiesOf, type RecordKind } from "../records/kind.ts";
import { usePause, useRecordLock } from "../records/lock.tsx";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import { PressDialog } from "../buttons/PressDialog.tsx";
import { useRecord, useSave } from "../records/queries.ts";
import { Refusal, useFocusOnRefusal } from "../records/Refusal.tsx";
import { ExtendedInput } from "../schemas/ExtendedInput.tsx";
import { ExtendedValues } from "../schemas/ExtendedValue.tsx";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { RecordRuns } from "./automations/RecordRuns.tsx";
import { toldAction } from "./actions.ts";
import { AskDialog } from "./AskDialog.tsx";
import { Awaited } from "./Awaited.tsx";
import { Calls } from "./Calls.tsx";
import { ForceDialog, type Forced, forceName } from "./Forcing.tsx";
import { MoveDialog } from "./Moving.tsx";
import { SettleDialog } from "./SettleDialog.tsx";
import { type Choices, toSettle } from "./settling.ts";
import { StepTimes } from "./StepTimes.tsx";
import { useFollowed, usePress, useRetry, useRuns } from "./queries.ts";
import "./workflows.css";

/** How many older automations are shown at once. */
const MORE = 20;

interface Props {
  kind: RecordKind<string>;
  record: AnyRecord;
  /** Time at which the record is shown, unless it is now. */
  at: string | null;
  schemas: ExtendedSchema[];
  /** Past or archived: nothing can be changed. */
  frozen: boolean;
}

/** What someone is typing in the fields of a step, on top of the record as it was then. */
interface Typing {
  base: AnyRecord;
  draft: RecordDraft<string>;
}

export function RecordWorkflows(props: Props) {
  const { kind, record, schemas, frozen } = props;
  const followed = useFollowed(kind, record.id);
  /** How many automations that are over: a few of them at first. */
  const [ended, setEnded] = useState(0);
  const started = useRuns(kind, record.id, ended);
  const locked = useRecordLock(kind);
  const paused = usePause();
  // Two workflows can have the same field: it is typed once.
  const [typing, setTyping] = useState<Typing | null>(null);
  /** From then on, leaving the page is watched. */
  const [typed, setTyped] = useState(false);
  const toSave = useRef<HTMLFormElement>(null);
  const fields = propertiesOf(kind, schemas);
  const save = useSave(kind, record.id, () => setTyping(null));
  // Each part has a name of its own: nothing is above them otherwise.
  const title = useBlockTitle("");

  if (!followed.data || !started.data) {
    const failed = [followed, started].find(({ error }) => error);
    if (!failed) return <Loading />;
    return <LoadFailure error={failed.error} retry={() => void failed.refetch()} />;
  }
  const { waiting, workflows, failures, calls } = followed.data;
  // Most records follow none.
  const { runs } = started.data;
  if ([workflows, failures, calls, runs].every(({ length }) => length === 0)) return null;
  if (props.at !== null) {
    return (
      <section className="card stack">
        <h2>{title || t.workflows.workflow}</h2>
        <p className="muted">{t.workflows.onlyNow}</p>
      </section>
    );
  }
  const base = typing?.base ?? record;
  const form: StepForm = {
    draft: typing?.draft ?? draftOf(kind, record, fields, schemas),
    typing: typing !== null,
    change: (extended) => {
      setTyped(true);
      if (save.error) save.reset();
      setTyping({ base, draft: { ...form.draft, extended } as RecordDraft<string> });
    },
    submit: () => {
      if (!typing || save.isPending) return;
      save.mutate({ version: base.version, input: inputOf(kind, typing.draft, fields, schemas) });
    },
    cancel: () => {
      setTyping(null);
      save.reset();
    },
    error: save.error,
    busy: save.isPending,
    toSave,
  };
  return (
    <div className="stack">
      {title && <h2 className="section-name">{title}</h2>}
      {failures.map((failure) => (
        <Failed
          key={failure.id}
          kind={kind}
          failure={failure}
          frozen={frozen || paused}
          idle={typing !== null || waiting}
        />
      ))}
      <Calls kind={kind} calls={calls} frozen={frozen || paused} />
      {workflows.map((workflow) => (
        <Followed
          key={workflow.id}
          {...props}
          fields={fields}
          workflow={workflow}
          waiting={waiting}
          form={frozen || locked ? null : form}
          canPress={!frozen && !paused}
        />
      ))}
      {runs.length > 0 && (
        <RecordRuns
          kind={kind}
          shown={started.data}
          canStop={!frozen && !paused}
          loading={started.isPlaceholderData}
          onMore={() => setEnded(runs.length + MORE)}
        />
      )}
      {typed && <Leaving typing={typing !== null} form={toSave} />}
    </div>
  );
}

function Leaving({ typing, form }: { typing: boolean; form: RefObject<HTMLFormElement | null> }) {
  return useUnsavedChanges(typing, form).dialog;
}

/** What an event would have done, if an action had not refused. */
function Failed({
  kind,
  failure,
  frozen,
  idle,
}: {
  kind: RecordKind<string>;
  failure: WorkflowFailure;
  /** Nothing can be done for now. */
  frozen: boolean;
  idle: boolean;
}) {
  const texts = t.workflows;
  const title = useId();
  const retry = useRetry(kind);
  const { by, id, retry: action } = failure;
  const why =
    by.kind === "event"
      ? texts.eventOf(named(by.object), named(by.labels))
      : by.kind === "records"
        ? texts.told.records(named(by.object))
        : by.kind === "expired"
          ? texts.expiration.told(by.after.amount ?? 0, by.after.unit)
          : by.kind === "timed"
            ? texts.timed.told(by.after.amount ?? 0, by.after.unit, null)
            : by.kind === "button" && named(by.labels);
  return (
    <section className="card stack tight" aria-labelledby={title}>
      <h2 id={title}>
        {by.kind === "timed"
          ? texts.timed.failed(named(failure.labels), toldAction(by.action))
          : failure.instance_id
            ? texts.notAdvanced(named(failure.labels))
            : texts.notStarted(named(failure.labels))}
      </h2>
      <p className="error">
        {textOf(failure.reason as unknown as Reason) ?? t.failures.invalid}
      </p>
      <p className="muted">{texts.failedAt(why || "", moment(failure.failed_at))}</p>
      {action && !frozen && (
        <>
          <p>{texts.correctThenRetry}</p>
          <div>
            <Button writes idle={idle} busy={retry.isPending} onClick={() => retry.mutate({ retry: action, id })}>
              {t.common.retry}
            </Button>
          </div>
          <ErrorNote error={retry.error} />
        </>
      )}
    </section>
  );
}

interface StepForm {
  draft: RecordDraft<string>;
  /** Something is not saved yet. */
  typing: boolean;
  change: (extended: RecordDraft<string>["extended"]) => void;
  submit: () => void;
  cancel: () => void;
  error: unknown;
  busy: boolean;
  toSave: RefObject<HTMLFormElement | null>;
}

function Followed({
  kind,
  record,
  schemas,
  fields,
  workflow,
  waiting,
  form,
  canPress,
}: Props & {
  /** Those of the record. */
  fields: Field[];
  workflow: FollowedWorkflow;
  waiting: boolean;
  /** `null`: the record cannot be changed. */
  form: StepForm | null;
  /** The server tells which buttons this person has, even without changing the record. */
  canPress: boolean;
}) {
  const texts = t.workflows;
  const title = useId();
  /** A step that is over, to see its fields. */
  const [past, setPast] = useState<string | null>(null);
  const [forced, setForced] = useState<Forced | null>(null);
  const [moved, setMoved] = useState<{ workflow: FollowedWorkflow; action: ScreenAction } | null>(null);
  const { steps, former, change_version: move } = workflow;
  const current = steps.find(({ key }) => key === workflow.step);
  const isPast = (step: FollowedStep) => step.left_at !== null && step !== current;
  const seen = [...steps, ...former].find((step) => isPast(step) && pastOf(step) === past);
  const pills = { seen, onSee: (step: FollowedStep) => setPast(step === seen ? null : pastOf(step)) };
  const of = (keys: string[]) =>
    keys.flatMap((key) => {
      const field = fields.find((one) => `extended.${one.key}` === key && !one.archived_at);
      return field ? [field] : [];
    });
  const now = of(current?.fields ?? []);
  return (
    <section className="card stack" aria-labelledby={title}>
      <h2 id={title}>{named(workflow.labels)}</h2>
      <ol className="workflow-pills" aria-label={texts.steps}>
        {steps.map((step) => (
          <li key={step.key}>
            {step === current ? (
              <span className="workflow-pill" aria-current="step">
                {named(step.labels)}
              </span>
            ) : isPast(step) ? (
              <PastPill step={step} {...pills} />
            ) : (
              <span className="workflow-pill">{named(step.labels)}</span>
            )}
          </li>
        ))}
      </ol>
      {former.length > 0 && (
        <div className="stack tight">
          <p className="muted">{texts.move.former}</p>
          <ol className="workflow-pills" aria-label={texts.move.former}>
            {former.map((step) => (
              <li key={pastOf(step)}>
                <PastPill step={step} {...pills} />
              </li>
            ))}
          </ol>
        </div>
      )}
      {seen?.left_at && (
        <Past
          kind={kind}
          id={record.id}
          schemas={schemas}
          title={texts.passedStep(named(workflow.labels), named(seen.labels))}
          fields={of(seen.fields)}
          leftAt={seen.left_at}
        />
      )}
      <p className="muted">
        {workflow.ended_at
          ? texts.endedAt(moment(workflow.ended_at))
          : texts.since(moment(workflow.arrived_at))}
      </p>
      {workflow.stays.length > 0 && <StepTimes key={workflow.entered_at} workflow={workflow} />}
      {workflow.planned.length > 0 ? (
        <Planned workflow={workflow} />
      ) : (
        workflow.expires && (
          <p>{texts.expiration.on(moment(workflow.expires.at), named(workflow.expires.to))}</p>
        )
      )}
      {move && canPress && (
        <div className="row">
          <span className="muted">{texts.versions.number(workflow.version)}</span>
          <Button writes idle={waiting || form?.typing} onClick={() => setMoved({ workflow, action: move })}>
            {named(move.names)}
          </Button>
        </div>
      )}
      {now.length > 0 &&
        (form ? (
          <Fields
            {...form}
            kind={kind}
            schemas={schemas}
            fields={now}
            title={texts.toFill(named(current!.labels))}
          />
        ) : (
          <ExtendedValues fields={now} values={record.extended} schemas={schemas} />
        ))}
      {!workflow.ended_at &&
        workflow.records.map((expected) => (
          <Awaited
            key={expected.transition}
            expected={expected}
            workflow={workflow.id}
            followed={{ object: kind.one, id: record.id }}
            canAdd={form !== null}
          />
        ))}
      {canPress && !workflow.ended_at && (
        <Buttons
          kind={kind}
          schemas={schemas}
          record={nameOf(record)}
          workflow={workflow}
          waiting={waiting}
          typing={form?.typing ?? false}
          onForce={(ways) => setForced({ ways, at: workflow })}
        />
      )}
      {/* Whatever happens to the record meanwhile, they tell it. */}
      {forced && <ForceDialog kind={kind} forced={forced} onClose={() => setForced(null)} />}
      {moved && <MoveDialog kind={kind} {...moved} onClose={() => setMoved(null)} />}
      <output className="muted">{waiting && texts.waiting}</output>
    </section>
  );
}

/** Two versions can have a step with the same key. */
/** What its step is still to do by itself, in order. It expires last. */
function Planned({ workflow: { planned, expires } }: { workflow: FollowedWorkflow }) {
  const texts = t.workflows.timed;
  const title = useId();
  return (
    <div className="stack tight">
      <h3 id={title}>{texts.coming}</h3>
      <ul className="workflow-planned" aria-labelledby={title}>
        {planned.map(({ at, action, guard }, rank) => (
          <li key={rank}>
            <strong>{moment(at)}</strong> · {toldAction(action)}
            {guard && <span className="muted"> · {texts.onlyIf(named(guard))}</span>}
          </li>
        ))}
        {expires && (
          <li>
            <strong>{moment(expires.at)}</strong> · {texts.expires(named(expires.to))}
          </li>
        )}
      </ul>
    </div>
  );
}

const pastOf = ({ key, version }: FollowedStep) => `${version ?? ""} ${key}`;

function PastPill({
  step,
  seen,
  onSee,
}: {
  step: FollowedStep;
  seen: FollowedStep | undefined;
  onSee: (step: FollowedStep) => void;
}) {
  return (
    <button
      type="button"
      className="workflow-pill"
      aria-label={t.workflows.seeStep(named(step.labels))}
      aria-pressed={seen === step}
      onClick={() => onSee(step)}
    >
      {named(step.labels)}
    </button>
  );
}

function Fields({
  kind,
  schemas,
  fields,
  title,
  draft,
  typing,
  change,
  submit,
  cancel,
  error,
  busy,
  toSave,
}: StepForm & {
  kind: RecordKind<string>;
  schemas: ExtendedSchema[];
  fields: Field[];
  title: string;
}) {
  useFocusOnRefusal(error, toSave);
  return (
    <form
      ref={toSave}
      noValidate
      className="stack tight"
      onSubmit={(event) => {
        event.preventDefault();
        submit();
      }}
    >
      <h3>{title}</h3>
      <ExtendedInput
        fields={fields}
        drafts={draft.extended}
        onChange={change}
        schemas={schemas}
        error={error}
        path="extended"
      />
      <Refusal kind={kind} error={error} fields={propertiesOf(kind, schemas)} />
      {typing && (
        <div className="row">
          <Button type="submit" primary busy={busy}>
            {t.common.save}
          </Button>
          <Button onClick={cancel}>{t.common.cancel}</Button>
        </div>
      )}
    </form>
  );
}

/** How people call this record, whatever its type. */
const nameOf = (record: AnyRecord) =>
  ["name", "first_name", "last_name"]
    .flatMap((key) => (record as unknown as Record<string, unknown>)[key] ?? [])
    .join(" ");

/** Nothing happened: no case of the button is met. */
const isUnmet = (error: unknown) =>
  error instanceof ApiError && error.reason?.reason === "condition_unmet";

type Values = { [key: string]: JsonValue };

interface Settling {
  button: FollowedButton;
  values: Values;
  records: RecordToSettle[];
  /** Another one each time that the server tells them. */
  round: number;
}

function Buttons({
  kind,
  schemas,
  record,
  workflow,
  waiting,
  typing,
  onForce,
}: {
  kind: RecordKind<string>;
  schemas: ExtendedSchema[];
  /** Its name. */
  record: string;
  workflow: FollowedWorkflow;
  waiting: boolean;
  typing: boolean;
  /** The cases of the same event. */
  onForce: (ways: ForcedWay[]) => void;
}) {
  const texts = t.workflows;
  /** The button whose step is to be confirmed. */
  const [sure, setSure] = useState<FollowedButton | null>(null);
  /** What the person has to see of the records before it is done, and what was typed. */
  const [settling, setSettling] = useState<Settling | null>(null);
  const press = usePress(kind, () => {
    setSure(null);
    setSettling(null);
  });
  const { reset } = press;
  // What was missing may be what is being typed.
  useEffect(() => {
    if (typing) reset();
  }, [typing, reset]);
  const { id, step, entered_at, buttons, forced } = workflow;
  if (buttons.length === 0 && forced.length === 0 && !press.error) return null;
  // Its guards are looked at now, not when the page was shown.
  const go = (button: FollowedButton, values: Values = {}, settled?: Choices) => {
    const { action, transition, asks } = button;
    const input = { step, entered_at, transition, values, ask: true, ...(settled && { settled }) };
    press.mutate(
      { action, id, input },
      {
        onError: (error) => {
          const records = toSettle(error);
          if (records) setSettling({ button, values, records, round: Date.now() });
          // What was typed stays there, to be corrected.
          else if (isUnmet(error) && asks.length === 0) setSure(null);
        },
      },
    );
  };
  const close = () => {
    setSure(null);
    setSettling(null);
    press.reset();
  };
  const title = (button: FollowedButton) =>
    record ? texts.asking.about(named(button.labels), record) : named(button.labels);
  const leads = [...new Set(forced.map(({ lead }) => lead))];
  return (
    <div className="stack tight">
      <div className="row">
        {buttons.map((button) => (
          <Button
            key={button.transition}
            primary
            writes
            idle={typing || waiting}
            busy={press.isPending}
            onClick={() =>
              button.confirm || button.asks.length > 0 ? setSure(button) : go(button)
            }
          >
            {named(button.action.names)}
          </Button>
        ))}
        {leads.map((lead) => {
          const ways = forced.filter((way) => way.lead === lead);
          return (
            <Button
              key={`force ${lead}`}
              writes
              idle={typing || waiting}
              aria-label={forceName(ways)}
              onClick={() => onForce(ways)}
            >
              {/* Beside the only button, it is clear which one. */}
              {leads.length === 1 && buttons.length === 1 && lead === buttons[0]!.transition
                ? texts.force.short
                : forceName(ways)}
            </Button>
          );
        })}
      </div>
      {typing && buttons.length + forced.length > 0 && <p className="muted">{texts.saveFirst}</p>}
      {!sure &&
        !settling &&
        (isUnmet(press.error) ? (
          <p role="alert" className="workflow-missing">
            {messageOf(press.error)}
          </p>
        ) : (
          <ErrorNote error={press.error} />
        ))}
      {settling && (
        <SettleDialog
          // Something else was found since: they choose again.
          key={settling.round}
          name={title(settling.button)}
          button={named(settling.button.labels)}
          records={settling.records}
          error={toSettle(press.error) ? null : press.error}
          busy={press.isPending}
          onGo={(settled) => go(settling.button, settling.values, settled)}
          onClose={close}
        />
      )}
      {sure && !settling && sure.asks.length > 0 && (
        <AskDialog
          kind={kind}
          schemas={schemas}
          button={sure}
          name={title(sure)}
          question={sure.question}
          error={press.error}
          busy={press.isPending}
          onGo={(values) => go(sure, values)}
          onClose={close}
        />
      )}
      {sure && !settling && sure.asks.length === 0 && (
        <PressDialog
          name={named(sure.labels)}
          question={sure.question ?? texts.sureHelp(named(sure.labels), named(workflow.labels))}
          error={press.error}
          busy={press.isPending}
          onGo={() => go(sure)}
          onClose={close}
        />
      )}
    </div>
  );
}

/** The fields of a step that is over, as they were when the record left it. */
function Past({
  kind,
  id,
  schemas,
  title,
  fields,
  leftAt,
}: {
  kind: RecordKind<string>;
  id: string;
  schemas: ExtendedSchema[];
  title: string;
  fields: Field[];
  leftAt: string;
}) {
  const record = useRecord(kind, id, leftAt);
  return (
    <section className="workflow-past stack tight" aria-label={title}>
      <h3>{title}</h3>
      <p className="muted">{t.workflows.asOf(moment(leftAt))}</p>
      {fields.length === 0 ? (
        <p>{t.workflows.noFieldThere}</p>
      ) : record.data ? (
        <ExtendedValues fields={fields} values={record.data.extended} schemas={schemas} />
      ) : record.error ? (
        <ErrorNote error={record.error} />
      ) : (
        <Loading />
      )}
    </section>
  );
}
