import { useEffect, useRef } from "react";
import { ApiError } from "../../api/error.ts";
import type { Identifying } from "../../api/types/Identifying.ts";
import type { WebhookContract } from "../../api/types/WebhookContract.ts";
import type { WebhookServiceView } from "../../api/types/WebhookServiceView.ts";
import type { WebhookTried } from "../../api/types/WebhookTried.ts";
import { useAction } from "../../api/useAction.ts";
import { identifierProblem } from "../../core/incoming.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { Button, Checkbox, ErrorNote, Labeled, Radios, Select } from "../../ui/controls.tsx";
import { choicesOf, type Draft, NONE, type Way, writtenIn } from "./identifier.ts";
import type { Marks } from "./structure.ts";

/** What the engine says of an expression that is badly written, when it is this method's. */
function scriptProblem(error: unknown, method: string) {
  const reason = error instanceof ApiError ? error.reason : undefined;
  return reason?.reason === "identifier_script" && reason.method === method ? reason : null;
}

/** What tells which order, or which client, a message of this method is about. */
export function Identifier({
  contract,
  method,
  marks,
  draft = NONE,
  onDraft,
  saved,
  service,
  error,
  missing,
}: {
  contract: WebhookContract;
  method: string;
  marks: Marks;
  draft: Draft | undefined;
  onDraft: (draft: Draft) => void;
  saved: Identifying | undefined;
  /** The service, if a message of this method came to it. */
  service: WebhookServiceView | null;
  error: unknown;
  /** Someone wanted to save without choosing anything. */
  missing: boolean;
}) {
  const texts = t.webhooks.identifier;
  const choices = choicesOf(contract, method, marks);
  const written = writtenIn(draft);
  const chosen = new Set(draft.fields.map((names) => names.join("\n")));
  const choiceOf = (names: string[]) =>
    choices.find((choice) => choice.names.join("\n") === names.join("\n"));
  // For another expression, the server knows once it is saved.
  const personal =
    (draft.way === "fields" && draft.fields.some((names) => choiceOf(names)?.personal)) ||
    (draft.way !== "none" && saved?.expression === written && saved.personal);
  const problem = scriptProblem(error, method);
  const wrong = problem ? texts.wrongAt(problem) : null;
  const section = useRef<HTMLElement>(null);
  // It may be far below what was clicked.
  useEffect(() => {
    if (missing || wrong) section.current?.scrollIntoView({ block: "nearest" });
  }, [missing, wrong]);
  return (
    <section ref={section} className="stack tight webhook-identifier" aria-label={texts.title(method)}>
      <div>
        <h3>{texts.title(method)}</h3>
        <p className="muted">{texts.help}</p>
      </div>
      <Radios<Way>
        label={texts.way}
        value={draft.way}
        onChange={(way) =>
          // What was chosen as fields is a start for whoever writes it.
          onDraft({ ...draft, way, expression: draft.expression || written })
        }
        options={[
          { value: "none", label: texts.ways.none },
          { value: "fields", label: texts.ways.fields },
          { value: "expression", label: texts.ways.expression },
        ]}
      />
      {draft.way === "fields" && (
        <>
          {draft.fields.length > 0 && (
            <ol className="chosen">
              {draft.fields.map((names) => {
                const name = names.join(".");
                return (
                  <li key={names.join("\n")}>
                    <code>{name}</code>
                    {!choiceOf(names) && <span className="warning">{texts.gone}</span>}
                    <button
                      type="button"
                      aria-label={t.common.removeThis(name)}
                      onClick={() =>
                        onDraft({ ...draft, fields: draft.fields.filter((one) => one !== names) })
                      }
                    >
                      ×
                    </button>
                  </li>
                );
              })}
            </ol>
          )}
          {choices.length > 0 ? (
            <Select
              label={draft.fields.length ? texts.addField : texts.field}
              help={draft.fields.length > 1 ? texts.joined : undefined}
              value=""
              onChange={(value) => {
                const names = choices[Number(value)]?.names;
                if (value && names) onDraft({ ...draft, fields: [...draft.fields, names] });
              }}
              options={[
                { value: "", label: texts.choose },
                ...choices.flatMap(({ names }, index) =>
                  chosen.has(names.join("\n")) ? [] : { value: String(index), label: names.join(".") },
                ),
              ]}
              error={missing ? texts.missingField : null}
            />
          ) : (
            <p className="muted">{texts.noField}</p>
          )}
        </>
      )}
      {draft.way === "expression" && (
        <Labeled
          label={texts.expression}
          help={texts.expressionHelp}
          error={missing ? texts.missingExpression : wrong}
        >
          {(attributes) => (
            <textarea
              {...attributes}
              className="webhook-expression"
              rows={4}
              spellCheck={false}
              autoComplete="off"
              autoCapitalize="off"
              placeholder="$.numero"
              value={draft.expression}
              onChange={(event) => onDraft({ ...draft, expression: event.target.value })}
            />
          )}
        </Labeled>
      )}
      {/* In French whatever the language: these are the words of the engine. */}
      {draft.way !== "none" && problem?.detail && (
        <p className="muted webhook-words" lang="fr">
          {problem.detail}
        </p>
      )}
      {draft.way !== "none" && (
        <Checkbox
          label={texts.shorten}
          help={texts.shortenHelp}
          checked={draft.shorten}
          onChange={(shorten) => onDraft({ ...draft, shorten })}
        />
      )}
      {personal && <p className="banner warm">{texts.personal}</p>}
      {service && written.trim() && (
        <Try key={`${written} ${draft.shorten}`} {...{ service, method }} expression={written} shorten={draft.shorten} />
      )}
    </section>
  );
}

/** What this would give on the last message received. Nothing is saved. */
function Try({
  service,
  method,
  expression,
  shorten,
}: {
  service: WebhookServiceView;
  method: string;
  expression: string;
  shorten: boolean;
}) {
  const texts = t.webhooks.identifier;
  const { api } = useTenant();
  const attempt = useAction({
    mutationFn: () =>
      api<WebhookTried>("POST", `/webhooks/services/${service.id}/identifier`, {
        contract_version: service.contract_version,
        method,
        expression,
        shorten,
      }),
  });
  const tried = attempt.data;
  return (
    <div className="stack tight">
      <div>
        <Button busy={attempt.isPending} onClick={() => attempt.mutate()}>
          {attempt.isPending ? texts.trying : texts.try}
        </Button>
      </div>
      <ErrorNote error={attempt.error} />
      <div aria-live="polite">
        {tried && !tried.event_id && <p className="muted">{texts.noMessage}</p>}
        {tried?.error && <p className="banner warm">{identifierProblem(tried.error)}</p>}
        {tried?.external_id && (
          <dl className="webhook-tried">
            <dt>{texts.obtained}</dt>
            <dd>
              <code>{tried.external_id}</code>
            </dd>
            {tried.external_id_full && (
              <>
                <dt>{texts.original}</dt>
                <dd>
                  <code>{tried.external_id_full}</code>
                </dd>
              </>
            )}
          </dl>
        )}
      </div>
    </div>
  );
}
