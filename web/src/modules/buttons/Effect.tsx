import { useId } from "react";
import type { BusinessEvent } from "../../api/types/BusinessEvent.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { useWorkflows } from "../workflows/queries.ts";
import { hearersOf } from "./effect.ts";

/** All that a button does, and what comes of it. */
export function Effect({ event }: { event: BusinessEvent }) {
  const texts = t.buttons;
  const title = useId();
  // Without them, the names are still there.
  const { data = [] } = useWorkflows();
  const hearers = hearersOf(event, data);
  return (
    <section className="card stack tight" aria-labelledby={title}>
      <h2 id={title}>{texts.effect}</h2>
      <p>{texts.sends(named(event.labels))}</p>
      <p>{texts.changesNothing}</p>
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
