/** Has a record follow the version of today: at which step, and why. */
import { useRef, useState } from "react";
import type { FollowedWorkflow } from "../../api/types/FollowedWorkflow.ts";
import type { ScreenAction } from "../../api/types/ScreenAction.ts";
import type { WorkflowMoveChoices } from "../../api/types/WorkflowMoveChoices.ts";
import { t } from "../../i18n/index.ts";
import { problemOf } from "../../i18n/messages.ts";
import { named } from "../../i18n/names.ts";
import {
  Button,
  Dialog,
  ErrorNote,
  LoadFailure,
  Loading,
  Select,
  TextInput,
} from "../../ui/controls.tsx";
import type { RecordKind } from "../records/kind.ts";
import { useFocusOnRefusal } from "../records/Refusal.tsx";
import { moment } from "../../ui/format.ts";
import { useMove, useMoveChoices } from "./queries.ts";

interface Props {
  kind: RecordKind<string>;
  /** As it was when it was asked. */
  workflow: FollowedWorkflow;
  action: ScreenAction;
  onClose: () => void;
}

export function MoveDialog(props: Props) {
  const choices = useMoveChoices(props.workflow.id);
  // Read again after a refusal: what was chosen stays, with the new version.
  if (choices.data) return <Choose {...props} choices={choices.data} />;
  return (
    <Dialog title={t.workflows.move.anyTitle} onClose={props.onClose}>
      {choices.error ? (
        <LoadFailure error={choices.error} retry={() => void choices.refetch()} />
      ) : (
        <Loading />
      )}
    </Dialog>
  );
}

function Choose({ kind, workflow, action, onClose, choices }: Props & { choices: WorkflowMoveChoices }) {
  const texts = t.workflows.move;
  const { version, steps, proposed } = choices;
  const [chosen, setChosen] = useState(proposed ?? "");
  const [reason, setReason] = useState("");
  const move = useMove(kind, onClose);
  const form = useRef<HTMLFormElement>(null);
  useFocusOnRefusal(move.error, form);
  const arrival = steps.find(({ key }) => key === chosen);
  // Gone in a version made since.
  const to = arrival ? chosen : "";
  const problems = { to: problemOf(move.error, "to"), reason: problemOf(move.error, "reason") };
  const current = workflow.steps.find(({ key }) => key === workflow.step);
  const { id, step, entered_at } = workflow;
  return (
    <Dialog title={texts.title(choices.name, version)} onClose={onClose}>
      <form
        ref={form}
        noValidate
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          if (move.isPending) return;
          move.mutate({ action, id, input: { step, entered_at, version, to, reason } });
        }}
      >
        <dl className="workflow-current">
          <dt>{texts.current}</dt>
          <dd>{texts.onVersion(current ? named(current.labels) : step, workflow.version)}</dd>
        </dl>
        <Select
          label={texts.step}
          value={to}
          onChange={(value) => {
            setChosen(value);
            if (problems.to) move.reset();
          }}
          options={[
            ...(to ? [] : [{ value: "", label: t.workflows.toChoose }]),
            ...steps.map(({ key, labels }) => ({ value: key, label: named(labels) })),
          ]}
          help={proposed && to === proposed ? texts.proposed : undefined}
          error={problems.to}
        />
        <TextInput
          label={t.workflows.force.reason}
          help={t.workflows.force.reasonHelp}
          maxLength={255}
          value={reason}
          onChange={(value) => {
            setReason(value);
            if (problems.reason) move.reset();
          }}
          error={problems.reason}
        />
        <div className="banner info">
          <div>
            <p>{texts.noAction}</p>
            {/* Always there: a screen reader only tells what changes inside. */}
            <output>
              {arrival?.is_end && <strong>{texts.ends}</strong>}
              {arrival?.expires_at && (
                <span>{t.workflows.expiration.fromNow(moment(arrival.expires_at))}</span>
              )}
              {arrival?.acts_later && <span>{t.workflows.timed.fromNow}</span>}
              {arrival?.goes_on && <strong>{texts.goesOn}</strong>}
            </output>
          </div>
        </div>
        {!problems.to && !problems.reason && <ErrorNote error={move.error} />}
        <div className="row">
          <Button type="submit" primary busy={move.isPending}>
            {texts.submit}
          </Button>
          <Button onClick={onClose}>{t.common.cancel}</Button>
        </div>
      </form>
    </Dialog>
  );
}
