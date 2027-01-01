/** On the page of a record: the outside services that its workflows call, as long as they did
 *  not answer. */
import { useId } from "react";
import type { WorkflowCall } from "../../api/types/WorkflowCall.ts";
import { moment } from "../../ui/format.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { Button, ErrorNote } from "../../ui/controls.tsx";
import type { RecordKind } from "../records/kind.ts";
import { placeOf, whyOf } from "./calls.ts";
import { useCallAgain } from "./queries.ts";

export function Calls({
  kind,
  calls,
  frozen,
}: {
  kind: RecordKind<string>;
  calls: WorkflowCall[];
  /** Nothing can be done for now. */
  frozen: boolean;
}) {
  const first = calls.filter(({ failed_at }) => failed_at === null);
  return (
    <>
      {calls.map(
        (call) =>
          call.failed_at && (
            <FailedCall key={call.id} kind={kind} call={call} since={call.failed_at} frozen={frozen} />
          ),
      )}
      <output className="workflow-calls muted">
        {first.length > 0 && t.workflows.calls.waiting(first.map(({ service }) => named(service)))}
      </output>
    </>
  );
}

function FailedCall({
  kind,
  call,
  since,
  frozen,
}: {
  kind: RecordKind<string>;
  call: WorkflowCall;
  since: string;
  frozen: boolean;
}) {
  const texts = t.workflows.calls;
  const title = useId();
  const again = useCallAgain(kind);
  const { id, again: action } = call;
  const next = call.soon
    ? texts.now
    : call.next_attempt_at
      ? texts.next(moment(call.next_attempt_at))
      : texts.setAside;
  return (
    <section className="card stack tight" aria-labelledby={title}>
      <h2 id={title}>{texts.failed(named(call.service))}</h2>
      <p className="error">{whyOf(call.reason)}</p>
      <p className="muted">{t.workflows.failedAt(placeOf(call), moment(since))}</p>
      <p>
        {call.moment !== "during" && `${texts.stays} `}
        {next}
      </p>
      {action && !frozen && (
        <div>
          <Button writes busy={again.isPending} onClick={() => again.mutate({ again: action, id })}>
            {t.common.retry}
          </Button>
        </div>
      )}
      <ErrorNote error={again.error} />
    </section>
  );
}
