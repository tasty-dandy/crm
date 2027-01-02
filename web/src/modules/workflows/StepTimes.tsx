/** How long a record was at each step: a bar of its passages in order, and the total of each step. */
import { useState } from "react";
import type { FollowedWorkflow } from "../../api/types/FollowedWorkflow.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { number } from "../../i18n/words.ts";
import { between, lasting } from "../../ui/format.ts";
import { timesOf } from "./stays.ts";

const COLORS = ["blue", "teal", "purple", "green", "orange", "pink"];

export function StepTimes({
  workflow: { stays, limit },
}: {
  workflow: Pick<FollowedWorkflow, "stays" | "limit">;
}) {
  const texts = t.workflows.stays;
  const [now] = useState(() => new Date());
  const times = timesOf(stays, now);
  const colorOf = (step: string) =>
    COLORS[times.findIndex((time) => time.step === step) % COLORS.length]!;
  const whole = times.reduce((sum, { total }) => sum + total, 0);
  // A sum under 1 would leave a part of the bar empty.
  const share = (days: number) => (whole > 0 ? (days / whole) * 100 : 1);
  const over = limit?.is_late ? lasting(between(limit.until, now)) : null;
  return (
    <div className="stack tight">
      {/* The table says the same. */}
      <div className="workflow-stays" aria-hidden="true">
        {stays.map(({ step, labels, since, until }) => {
          const days = Math.max(between(since, until ?? now), 0);
          return (
            <span
              key={since}
              className={colorOf(step)}
              style={{ flexGrow: share(days) }}
              title={`${named(labels)} : ${lasting(days)}`}
            />
          );
        })}
      </div>
      <table className="workflow-times" aria-label={texts.title}>
        <thead>
          <tr>
            <th scope="col">{texts.step}</th>
            <th scope="col">{texts.spent}</th>
            <th scope="col">{texts.times}</th>
          </tr>
        </thead>
        <tbody>
          {times.map(({ step, labels, total, now: here, passages }) => (
            <tr key={step}>
              <th scope="row">
                <span className={`workflow-dot ${colorOf(step)}`} aria-hidden="true" /> {named(labels)}
              </th>
              <td>
                {here !== null && lasting(here) !== lasting(total)
                  ? texts.now(lasting(total), lasting(here))
                  : lasting(total)}{" "}
                {here !== null && over && <span className="chip grave">{texts.over(over)}</span>}
              </td>
              <td>{number(passages)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
