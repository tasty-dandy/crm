/** The records of the production that a new duration has leave sooner. */
import { useState } from "react";
import type { RecordsSooner } from "../api/types/RecordsSooner.ts";
import { t } from "../i18n/index.ts";
import { named } from "../i18n/names.ts";
import { dayAndYearOf } from "../ui/format.ts";

/** They are always told this long before. */
const NOTICE = 30 * 24 * 3600 * 1000;

export function Sooner({ sooner }: { sooner: RecordsSooner[] }) {
  const texts = t.retention;
  const [from] = useState(() => dayAndYearOf(new Date(Date.now() + NOTICE).toISOString()));
  if (sooner.length === 0) return null;
  return (
    <section className="card stack" aria-label={texts.sooner}>
      <h2>{texts.sooner}</h2>
      {sooner.map(({ object, names, count, empties }) => (
        <p key={object} className="banner warm">
          <span>
            {named(names)}
            {t.common.colon}
            <strong>{texts.more(count)}</strong> {texts.from(count, from, empties)}
          </span>
        </p>
      ))}
    </section>
  );
}
