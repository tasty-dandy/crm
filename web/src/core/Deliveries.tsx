import { useState } from "react";
import type { DeliveredRecord } from "../api/types/DeliveredRecord.ts";
import type { Delivery } from "../api/types/Delivery.ts";
import { t } from "../i18n/index.ts";
import { named } from "../i18n/names.ts";
import { Button } from "../ui/controls.tsx";
import { recordText } from "./deliveries.ts";

/** More would hide the rest of the page. */
const SHOWN = 5;

/** The records that the modules bring to the production, before it is done. */
export function Deliveries({ deliveries, copy }: { deliveries: Delivery[]; copy: string }) {
  const texts = t.reference;
  if (deliveries.length === 0) return null;
  return (
    <section className="card stack">
      <h2>{texts.arriving}</h2>
      {deliveries.map(({ plurals, added, corrected, kept }) => (
        // Two objects of a tenant can have the same name, not the same records.
        <div
          key={[...added, ...corrected, ...kept].map(({ name }) => name).join()}
          className="stack tight"
        >
          <h3>{named(plurals)}</h3>
          <ul className="deliveries">
            <Part records={added} count={texts.addedCount} />
            <Part records={corrected} count={texts.corrected} />
            <Part records={kept} count={texts.kept} kept />
          </ul>
        </div>
      ))}
      <p className="muted">{texts.testStays(copy)}</p>
    </section>
  );
}

function Part({
  records,
  count,
  kept = false,
}: {
  records: DeliveredRecord[];
  count: (count: number) => string;
  kept?: boolean;
}) {
  const [all, setAll] = useState(false);
  if (records.length === 0) return null;
  const shown = all ? records : records.slice(0, SHOWN);
  return (
    <li>
      <strong>{count(records.length)}</strong>
      <ul>
        {shown.map((record, index) => (
          // Two of them can have the same name.
          // oxlint-disable-next-line react/no-array-index-key
          <li key={index}>{recordText(record, kept)}</li>
        ))}
      </ul>
      {shown.length < records.length && (
        <Button onClick={() => setAll(true)}>{t.reference.others(records.length - SHOWN)}</Button>
      )}
    </li>
  );
}
