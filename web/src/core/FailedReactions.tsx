import { useQuery, useQueryClient } from "@tanstack/react-query";
import { type Refusal, refusal } from "../api/client.ts";
import type { EventFailure } from "../api/types/EventFailure.ts";
import type { Names } from "../api/types/Names.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { messageOf } from "../i18n/messages.ts";
import { ownName } from "../i18n/names.ts";
import { Button, ErrorNote } from "../ui/controls.tsx";
import { moment } from "../ui/format.ts";
import { useTenant } from "./tenant.ts";

/** Events that a module could not handle. Nothing is shown when all is well. */
export function FailedReactions() {
  const { tenant, api } = useTenant();
  const failures = useQuery({
    queryKey: [tenant.id, "failed-reactions"],
    queryFn: () => api<EventFailure[]>("GET", "/events/failures"),
  });
  if (!failures.data?.length) return <ErrorNote error={failures.error} />;
  return (
    <section className="card stack" aria-labelledby="failed-reactions">
      <h2 id="failed-reactions">{t.core.failedReactions}</h2>
      <p className="muted">{t.core.failedReactionsHelp}</p>
      <ul className="stack">
        {failures.data.map((failure) => (
          <FailedReaction key={failure.id} failure={failure} />
        ))}
      </ul>
    </section>
  );
}

/** What is no longer installed only has its technical name. */
const nameOr = (names: Names | null, technical: string) => (names ? ownName(names) : technical);

function FailedReaction({ failure }: { failure: EventFailure }) {
  const { tenant, api } = useTenant();
  const queryClient = useQueryClient();
  const retry = useAction({
    mutationFn: () => api<void>("POST", `/events/failures/${failure.id}/retry`),
    onSuccess: () =>
      queryClient.invalidateQueries({ queryKey: [tenant.id, "failed-reactions"] }),
  });
  const object = nameOr(failure.object_names, failure.object_type);
  const event = nameOr(failure.event_names, failure.event);
  return (
    <li className="stack tight">
      <div className="row apart">
        <div className="lines">
          <strong>
            {object}
            {t.common.colon}
            {event}
          </strong>
          <span>
            {nameOr(failure.listener_names, failure.listener)}
            {t.common.colon}
            {messageOf(refusal(failure.error as Refusal))}
          </span>
          <small>
            <time dateTime={failure.occurred_at}>{moment(failure.occurred_at)}</time>
            {failure.waiting > 0 && ` · ${t.core.waitingBehind(failure.waiting)}`}
          </small>
        </div>
        <Button writes busy={retry.isPending} onClick={() => retry.mutate()}>
          {t.core.tryAgain}
        </Button>
      </div>
      <ErrorNote error={retry.error} />
    </li>
  );
}
