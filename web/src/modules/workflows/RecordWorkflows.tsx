/** On the page of a record: the workflows that it follows, and what makes it advance. */
import { type RefObject, useId, useRef, useState } from "react";
import type { Field } from "../../api/types/Field.ts";
import type { FollowedButton } from "../../api/types/FollowedButton.ts";
import type { FollowedWorkflow } from "../../api/types/FollowedWorkflow.ts";
import type { WorkflowFailure } from "../../api/types/WorkflowFailure.ts";
import { t } from "../../i18n/index.ts";
import { textOf } from "../../i18n/messages.ts";
import { named } from "../../i18n/names.ts";
import type { Reason } from "../../i18n/words.ts";
import {
  Button,
  Dialog,
  ErrorNote,
  LoadFailure,
  Loading,
  useUnsavedChanges,
} from "../../ui/controls.tsx";
import { moment } from "../../ui/format.ts";
import { draftOf, inputOf, type RecordDraft } from "../records/form.ts";
import { type AnyRecord, propertiesOf, type RecordKind } from "../records/kind.ts";
import { useRecordLock } from "../records/lock.tsx";
import { useRecord, useSave } from "../records/queries.ts";
import { Refusal, useFocusOnRefusal } from "../records/Refusal.tsx";
import { ExtendedInput } from "../schemas/ExtendedInput.tsx";
import { ExtendedValues } from "../schemas/ExtendedValue.tsx";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { Awaited } from "./Awaited.tsx";
import { Calls } from "./Calls.tsx";
import { useFollowed, usePress, useRetry } from "./queries.ts";
import "./workflows.css";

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
  const locked = useRecordLock(kind);
  // Two workflows can have the same field: it is typed once.
  const [typing, setTyping] = useState<Typing | null>(null);
  /** From then on, leaving the page is watched. */
  const [typed, setTyped] = useState(false);
  const toSave = useRef<HTMLFormElement>(null);
  const fields = propertiesOf(kind, schemas);
  const save = useSave(kind, record.id, () => setTyping(null));

  if (!followed.data) {
    if (!followed.error) return <Loading />;
    return <LoadFailure error={followed.error} retry={() => void followed.refetch()} />;
  }
  const { waiting, workflows, failures, calls } = followed.data;
  // Most records follow none.
  if (workflows.length === 0 && failures.length === 0 && calls.length === 0) return null;
  if (props.at !== null) {
    return (
      <section className="card stack">
        <h2>{t.workflows.workflow}</h2>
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
      {failures.map((failure) => (
        <Failed
          key={failure.id}
          kind={kind}
          failure={failure}
          canRetry={!frozen && !locked}
          idle={typing !== null || waiting}
        />
      ))}
      <Calls kind={kind} calls={calls} canRetry={!frozen && !locked} />
      {workflows.map((workflow) => (
        <Followed
          key={workflow.id}
          {...props}
          fields={fields}
          workflow={workflow}
          waiting={waiting}
          form={frozen || locked ? null : form}
        />
      ))}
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
  canRetry,
  idle,
}: {
  kind: RecordKind<string>;
  failure: WorkflowFailure;
  canRetry: boolean;
  idle: boolean;
}) {
  const texts = t.workflows;
  const title = useId();
  const retry = useRetry(kind);
  const { by } = failure;
  const why =
    by.kind === "event"
      ? texts.eventOf(named(by.object), named(by.labels))
      : by.kind === "records"
        ? texts.told.records(named(by.object))
        : named(by.labels);
  return (
    <section className="card stack tight" aria-labelledby={title}>
      <h2 id={title}>
        {failure.instance_id
          ? texts.notAdvanced(named(failure.labels))
          : texts.notStarted(named(failure.labels))}
      </h2>
      <p className="error">
        {textOf(failure.reason as unknown as Reason) ?? t.failures.invalid}
      </p>
      <p className="muted">{texts.failedAt(why, moment(failure.failed_at))}</p>
      {canRetry && (
        <>
          <p>{texts.correctThenRetry}</p>
          <div>
            <Button writes idle={idle} busy={retry.isPending} onClick={() => retry.mutate(failure.id)}>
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
}: Props & {
  /** Those of the record. */
  fields: Field[];
  workflow: FollowedWorkflow;
  waiting: boolean;
  /** `null`: the record cannot be changed. */
  form: StepForm | null;
}) {
  const texts = t.workflows;
  const title = useId();
  /** Key of a step that is over, to see its fields. */
  const [past, setPast] = useState<string | null>(null);
  const current = workflow.steps.find(({ key }) => key === workflow.step);
  const seen = workflow.steps.find(({ key, left_at }) => key === past && left_at !== null);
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
        {workflow.steps.map(({ key, labels, left_at }) => (
          <li key={key}>
            {key === workflow.step ? (
              <span className="workflow-pill" aria-current="step">
                {named(labels)}
              </span>
            ) : left_at ? (
              <button
                type="button"
                className="workflow-pill"
                aria-label={texts.seeStep(named(labels))}
                aria-pressed={seen?.key === key}
                onClick={() => setPast(past === key ? null : key)}
              >
                {named(labels)}
              </button>
            ) : (
              <span className="workflow-pill">{named(labels)}</span>
            )}
          </li>
        ))}
      </ol>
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
          : texts.since(moment(workflow.entered_at))}
      </p>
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
      {form && !workflow.ended_at && (
        <Buttons kind={kind} workflow={workflow} waiting={waiting} typing={form.typing} />
      )}
      <output className="muted">{waiting && texts.waiting}</output>
    </section>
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

function Buttons({
  kind,
  workflow,
  waiting,
  typing,
}: {
  kind: RecordKind<string>;
  workflow: FollowedWorkflow;
  waiting: boolean;
  typing: boolean;
}) {
  const texts = t.workflows;
  /** The button whose step is to be confirmed. */
  const [sure, setSure] = useState<FollowedButton | null>(null);
  const press = usePress(kind, () => setSure(null));
  const { id, step, entered_at, buttons } = workflow;
  if (buttons.length === 0 && !press.error) return null;
  const go = ({ transition }: FollowedButton) => press.mutate({ id, step, entered_at, transition });
  const missing = buttons.filter(({ met }) => !met);
  return (
    <div className="stack tight">
      <div className="row">
        {buttons.map((button) => (
          <Button
            key={button.transition}
            primary
            writes
            idle={!button.met || typing || waiting}
            busy={press.isPending}
            onClick={() => (button.confirm ? setSure(button) : go(button))}
          >
            {named(button.labels)}
          </Button>
        ))}
      </div>
      {missing.map(
        ({ transition, otherwise }) =>
          otherwise && (
            <p key={transition} className="muted">
              {named(otherwise)}
            </p>
          ),
      )}
      {typing && buttons.length > 0 && <p className="muted">{texts.saveFirst}</p>}
      {!sure && <ErrorNote error={press.error} />}
      {sure && (
        <Dialog
          title={texts.sure}
          onClose={() => {
            setSure(null);
            press.reset();
          }}
        >
          <p>{texts.sureHelp(named(sure.labels), named(workflow.labels))}</p>
          <ErrorNote error={press.error} />
          <div className="row">
            <Button primary busy={press.isPending} onClick={() => go(sure)}>
              {named(sure.labels)}
            </Button>
            <Button
              onClick={() => {
                setSure(null);
                press.reset();
              }}
            >
              {t.common.cancel}
            </Button>
          </div>
        </Dialog>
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
