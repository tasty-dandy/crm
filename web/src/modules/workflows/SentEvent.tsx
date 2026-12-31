/** In the middle of a workflow: what comes of the event that an action sends. */
import { useId } from "react";
import type { WorkflowDetail } from "../../api/types/WorkflowDetail.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { LoadFailure, Loading } from "../../ui/controls.tsx";
import { targetOf } from "../buttons/effect.ts";
import { useApplicationEvents } from "../events/queries.ts";
import { useWorkflows } from "./queries.ts";
import { hearersWith } from "./sending.ts";

export function SentEvent({
  target,
  workflow,
}: {
  /** The event, as the action names it. */
  target: string;
  /** This one, as it is being changed. */
  workflow: Pick<WorkflowDetail, "id" | "labels" | "definition">;
}) {
  const texts = t.workflows.sending;
  const title = useId();
  const { data, error, refetch } = useApplicationEvents();
  // Without them, the names are still there.
  const { data: workflows = [] } = useWorkflows();
  if (!data) return error ? <LoadFailure error={error} retry={() => void refetch()} /> : <Loading />;
  const event = data.own.find((one) => targetOf(one) === target);
  // It is gone: the grid says it.
  if (!event) return null;
  const hearers = hearersWith(event, workflows, workflow);
  return (
    <section className="card stack tight" aria-labelledby={title}>
      <h2 id={title}>{texts.title}</h2>
      <p>{texts.sends(named(event.labels))}</p>
      {hearers.length > 0 ? (
        <>
          <h3>{t.events.heardBy}</h3>
          <ul className="stack tight">
            {hearers.map((one) => (
              <li key={one}>{one}</li>
            ))}
          </ul>
        </>
      ) : (
        <p className="banner warm">{texts.unheard}</p>
      )}
    </section>
  );
}
