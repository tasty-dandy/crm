/** What a transaction would do with a message: nothing of it is saved. */
import { useEffect, useId, useRef } from "react";
import { ApiError } from "../../api/error.ts";
import type { TransactionStep } from "../../api/types/TransactionStep.ts";
import type { TransactionTrial } from "../../api/types/TransactionTrial.ts";
import type { TransactionTrialEffect } from "../../api/types/TransactionTrialEffect.ts";
import { IncomingProblem, IncomingWarnings } from "../../core/IncomingProblem.tsx";
import { useMembers } from "../../core/queries.ts";
import { t } from "../../i18n/index.ts";
import { messageOf } from "../../i18n/messages.ts";
import { named } from "../../i18n/names.ts";
import { Code } from "../../ui/code/index.tsx";
import { Button, ErrorNote } from "../../ui/controls.tsx";
import type { ExtendedSchema } from "../schemas/schema.ts";
import type { Target } from "./steps.ts";
import { triedRow } from "./trial.ts";

const LOOKS: Record<TransactionTrialEffect, string> = {
  added: "customer",
  changed: "primary",
  unchanged: "inactive",
  archived: "prospect",
  removed: "prospect",
};

export function Trial({
  message,
  onMessage,
  onTry,
  busy,
  error,
  result,
  steps,
  targets,
  schemas,
}: {
  /** What the editor starts with. */
  message: string;
  onMessage: (message: string) => void;
  onTry: () => void;
  busy: boolean;
  /** Nothing could be tried. */
  error: unknown;
  result: TransactionTrial | undefined;
  /** Those that were tried. */
  steps: TransactionStep[];
  targets: Target[];
  schemas: ExtendedSchema[];
}) {
  const texts = t.transactions.trial;
  const zone = useRef<HTMLElement>(null);
  const title = useId();
  // It opens below what was clicked.
  useEffect(() => {
    zone.current?.scrollIntoView({ block: "nearest" });
    zone.current?.focus({ preventScroll: true });
  }, []);
  const field = error instanceof ApiError ? error.field : null;
  const ofMessage = field === "message";
  return (
    <section ref={zone} className="transaction-trial" aria-label={texts.open} tabIndex={-1}>
      <section className="card stack tight" aria-labelledby={`${title}-message`}>
        <h3 id={`${title}-message`}>{texts.message}</h3>
        <p className="muted">{texts.messageHelp}</p>
        <Code label={texts.message} value={message} onChange={onMessage} />
        {ofMessage && (
          <p role="alert" className="error">
            {messageOf(error)}
          </p>
        )}
        <div>
          <Button primary busy={busy} onClick={onTry}>
            {busy ? texts.trying : texts.try}
          </Button>
        </div>
      </section>
      <section className="card stack tight" aria-labelledby={`${title}-result`}>
        <h3 id={`${title}-result`}>{texts.result}</h3>
        {field?.startsWith("steps[") ? (
          <p role="alert" className="error">
            {t.services.toFix}
          </p>
        ) : (
          !ofMessage && <ErrorNote error={error} />
        )}
        <div aria-live="polite" className="stack tight">
          {result ? (
            <Result result={result} steps={steps} targets={targets} schemas={schemas} />
          ) : (
            !error && <p className="muted">{busy ? texts.trying : texts.before}</p>
          )}
        </div>
      </section>
    </section>
  );
}

function Result({
  result,
  steps,
  targets,
  schemas,
}: {
  result: TransactionTrial;
  steps: TransactionStep[];
  targets: Target[];
  schemas: ExtendedSchema[];
}) {
  const texts = t.transactions.trial;
  const { error, rows, more, warnings } = result;
  const isWarned = warnings.told.length > 0;
  const members = useMembers().data;
  const member = (id: string) => members?.find((one) => one.id === id)?.name ?? t.links.hidden;
  const nameOf = (table: string) => {
    const found = targets.find((one) => one.table === table);
    return found ? named(found.labels) : table;
  };
  return (
    <>
      {isWarned && (
        <div className="banner warm">
          <div>
            <ul>
              <IncomingWarnings warnings={warnings} />
            </ul>
            {!error && texts.warned}
          </div>
        </div>
      )}
      {error ? (
        <div className="banner grave">
          <div>
            <ul>
              <IncomingProblem error={error} />
            </ul>
            {texts.failed}
          </div>
        </div>
      ) : (
        <p className="banner good">{texts.done}</p>
      )}
      {rows.length === 0 && !error && <p className="muted">{texts.nothing}</p>}
      {rows.length > 0 && (
        <>
          {error && <p>{texts.stepsBefore}</p>}
          <div className="table-card">
            <table aria-label={texts.result}>
              <thead>
                <tr>
                  <th scope="col">{t.transactions.table}</th>
                  <th scope="col">{texts.row}</th>
                  <th scope="col">{texts.effect}</th>
                </tr>
              </thead>
              <tbody>
                {rows.map((row, index) => {
                  const { title, values } = triedRow(row, steps, schemas, member);
                  return (
                    <tr key={index}>
                      <td data-label={t.transactions.table}>{nameOf(row.table)}</td>
                      <td data-label={texts.row}>
                        <strong>{title ?? texts.unnamed}</strong>
                        {row.hidden && <p className="muted">{texts.hidden}</p>}
                        {values.length > 0 && (
                          <ul className="muted">
                            {values.map(({ key, label, text }) => (
                              <li key={key}>
                                {label}
                                {t.common.colon}
                                {text}
                              </li>
                            ))}
                          </ul>
                        )}
                      </td>
                      <td data-label={texts.effect}>
                        <span className={`chip ${LOOKS[row.effect]}`}>{texts.effects[row.effect]}</span>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
          {more > 0 && <p className="muted">{texts.more(more)}</p>}
        </>
      )}
    </>
  );
}
