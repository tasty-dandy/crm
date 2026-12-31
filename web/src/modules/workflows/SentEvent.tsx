/** In the middle of a workflow or of an automation: what comes of the event that it sends. */
import { useId } from "react";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { LoadFailure, Loading } from "../../ui/controls.tsx";
import { targetOf } from "../buttons/effect.ts";
import { useApplicationEvents } from "../events/queries.ts";
import { useWorkflows } from "./queries.ts";
import { type Changed, hearersWith } from "./sending.ts";

export function SentEvent({
  target,
  changed,
}: {
  /** The event, as the action names it. */
  target: string;
  /** What sends it, as it is being changed. */
  changed: Changed;
}) {
  const texts = changed.object === "automation" ? t.automations.sending : t.workflows.sending;
  const title = useId();
  const { data, error, refetch } = useApplicationEvents();
  // Without them, the names are still there.
  const { data: workflows = [] } = useWorkflows();
  if (!data) return error ? <LoadFailure error={error} retry={() => void refetch()} /> : <Loading />;
  const event = data.own.find((one) => targetOf(one) === target);
  // It is gone: the grid says it.
  if (!event) return null;
  const hearers = hearersWith(event, workflows, changed);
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
