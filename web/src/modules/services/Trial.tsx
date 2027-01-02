/**
 * Trying a service while someone sets it: what would leave is shown before anything does, and what
 * is kept of the answer follows its script. The server calls the site, never this page.
 */
import { useId, useState } from "react";
import { ApiError } from "../../api/error.ts";
import type { Action } from "../../api/types/Action.ts";
import type { ServiceAction } from "../../api/types/ServiceAction.ts";
import type { ServiceRequest } from "../../api/types/ServiceRequest.ts";
import type { ServiceTrial } from "../../api/types/ServiceTrial.ts";
import type { ServiceTrouble } from "../../api/types/ServiceTrouble.ts";
import type { ServiceTry } from "../../api/types/ServiceTry.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { messageOf } from "../../i18n/messages.ts";
import { ownName } from "../../i18n/names.ts";
import { Button, Checkbox, ErrorNote, LinkButton } from "../../ui/controls.tsx";
import { useSettled } from "../../ui/useSettled.ts";
import type { Choice } from "../records/Picker.tsx";
import { RecordChoice } from "../records/RecordChoice.tsx";
import type { Readable } from "../transactions/proposals.ts";
import { contractPath } from "./address.ts";
import { givenAs, pretty, resultText, triedKeys } from "./draft.ts";
import { type PartProps, ScriptEditor, TroubleNote, type Typed, TypedInput } from "./parts.tsx";
import { useTold } from "./queries.ts";

/** Key of the record, among what a service is given. The same on the server. */
const RECORD = "record";

export interface Live {
  on: boolean;
  busy: boolean;
  /** `null`: once it is saved. */
  set: ((on: boolean) => void) | null;
}

interface Props extends PartProps {
  /** What is asked with, and where. `null` while the method is not known. */
  asking: { action: Action<ServiceAction>; address: string; body: (asked: ServiceTry) => unknown } | null;
  /** `null` if this person cannot try it. */
  target: { table: string; name: string } | null;
  answer: Readable[];
  live: Live | null;
  /** Really calls. */
  onCall: (asked: ServiceTry) => Promise<ServiceTrial>;
  /** What a script has to say, for its editor above. */
  children: (told: ServiceTrial | null) => React.ReactNode;
}

/** All that follows from a try. `children`: what is above, that shows what is wrong in it. */
export function Trial(props: Props) {
  const { settings, asking, target, live, onCall, children, answer: fields, ...parts } = props;
  const { inputs, effect } = settings;
  const texts = t.services;
  const id = useId();
  const [record, setRecord] = useState<Choice | null>(null);
  const [typed, setTyped] = useState<Typed>({});
  /** What the site answered for good, once someone called it. */
  const [received, setReceived] = useState<{ answer: unknown } | null>(null);
  const [call, setCall] = useState<{ trial: ServiceTrial } | { error: unknown } | "busy" | null>(null);
  const keys = triedKeys(inputs);

  const lacks =
    (target !== null && record === null) ||
    inputs.some(({ id: input, required }) => required && !typed[input]?.trim());
  const given = {
    ...(record && { [RECORD]: record.id }),
    ...Object.fromEntries(
      inputs.map(({ id: input, type }, index) => [keys[index]!, givenAs(type, typed[input] ?? "")]),
    ),
  };
  const now: ServiceTry = { inputs: lacks ? null : given, call: false, ...received };
  // Written as a text: it only changes with what it says.
  const said = asking && JSON.stringify(asking.body(now));
  const settled = useSettled(said);
  const told = useTold(
    asking?.action ?? NO_ACTION,
    asking?.address ?? "",
    settled === null ? null : (JSON.parse(settled) as unknown),
  );
  const trial = told.error ? null : (told.data ?? null);
  const waits = said !== settled || told.isFetching;
  const error = call !== null && call !== "busy" && "error" in call ? call.error : told.error;
  const field = error instanceof ApiError ? (error.field ?? "") : "";
  const problem = (key: string) => (field === `inputs.${key}` ? messageOf(error) : null);
  const placed = field.startsWith("inputs.");
  const last = call !== null && call !== "busy" && "trial" in call ? call.trial : null;
  // Whether it really calls is being saved: it has to be known first.
  const ready = !live?.busy && !lacks && !waits && trial !== null && trial.trouble === null;

  const forget = () => setCall(null);
  async function ask() {
    setCall("busy");
    try {
      const done = await onCall({ inputs: given, call: true });
      setCall({ trial: done });
      if (!done.trouble && !done.example) setReceived({ answer: done.answer });
    } catch (refused) {
      setCall({ error: refused });
    }
  }

  return (
    <>
      {children(trial)}
      <section className="card stack" aria-label={texts.try}>
        <h2>{texts.try}</h2>
        {live && (
          <>
            {!live.on && <p className="banner plain">{texts.notSent}</p>}
            <Checkbox
              label={texts.callReally}
              checked={live.on}
              disabled={live.set === null || live.busy}
              {...(live.set === null && { help: texts.callReallyFirst })}
              onChange={(on) => live.set?.(on)}
            />
          </>
        )}
        <form
          noValidate
          className="stack tight"
          onSubmit={(event) => {
            event.preventDefault();
            if (ready && call !== "busy") void ask();
          }}
        >
          {target && (
            <RecordChoice
              target={target.table}
              chosen={record}
              onChoose={(one) => {
                setRecord(one);
                forget();
              }}
              label={texts.tryWith(target.name)}
              searchLabel={texts.findRecord}
              noMatch={t.links.noMatch}
              none={texts.noRecord}
              error={problem(RECORD)}
            />
          )}
          {inputs.length > 0 && (
            <div className="service-line">
              {inputs.map((input, index) => (
                <TypedInput
                  key={input.id}
                  input={input}
                  typed={typed}
                  onType={(next) => {
                    setTyped(next);
                    forget();
                  }}
                  error={problem(keys[index]!)}
                />
              ))}
            </div>
          )}
          <section className="stack tight" aria-labelledby={`${id}-leaves`}>
            <h3 id={`${id}-leaves`}>{texts.leaves}</h3>
            <div aria-live="polite" className={`stack tight${waits ? " stale" : ""}`}>
              {lacks ? (
                <p className="muted">{texts.leavesFirst}</p>
              ) : (
                trial && (
                  <>
                    {trial.request && <Leaving request={trial.request} />}
                    {trial.trouble ? (
                      <TroubleNote trouble={trial.trouble} />
                    ) : (
                      <p className="banner good">{texts.conforms}</p>
                    )}
                  </>
                )
              )}
              {!placed && <ErrorNote error={error} />}
            </div>
          </section>
          <div>
            <Button type="submit" primary data-continues idle={!ready} busy={call === "busy"}>
              {asking ? ownName(asking.action.names) : texts.try}
            </Button>
          </div>
          <div aria-live="polite" className="stack tight">
            {last?.trouble && <CallTrouble trouble={last.trouble} />}
            {last && !last.trouble && (
              <p className="banner good">{last.example ? texts.exampleAnswer : texts.answered}</p>
            )}
          </div>
        </form>
      </section>
      <section className="card stack tight" aria-label={texts.answer}>
        <h2>{texts.answer}</h2>
        <div className="service-sides">
          <div className="stack tight">
            <h3>{received ? texts.received : texts.announced}</h3>
            {trial && !trial.trouble?.failure.reason.startsWith("service_method") && (
              <>
                {trial.answer === null || trial.answer === undefined ? (
                  <p className="muted">{texts.emptyAnswer}</p>
                ) : (
                  <pre className="event-content">{pretty(trial.answer)}</pre>
                )}
                {!received && <p className="muted">{texts.announcedHelp}</p>}
              </>
            )}
          </div>
          <div className="stack tight">
            <ScriptEditor
              {...parts}
              settings={settings}
              script="keep"
              label={texts.kept}
              trouble={trial?.unread ?? null}
              readable={fields}
              given={[]}
            />
            <p className="muted">{effect === "reads" ? texts.keptHelp : texts.keptMaybe}</p>
            <div aria-live="polite" className={waits ? "stale" : undefined}>
              {trial && settings.keep.trim() !== "" && <Kept trial={trial} />}
            </div>
          </div>
        </div>
      </section>
    </>
  );
}

const NO_ACTION: Action<ServiceAction> = { key: "try", names: { fr: "", en: "", es: "", de: "", it: "" }, off: null };

/** A site that nobody approved yet: what would have left is above, and the contract is a click away. */
function CallTrouble({ trouble }: { trouble: ServiceTrouble }) {
  const { path } = useTenant();
  const { failure } = trouble;
  return (
    <>
      <TroubleNote trouble={trouble} />
      {failure.reason === "service_site_to_approve" && (
        <div>
          <LinkButton to={path(contractPath(failure.contract))}>
            {t.contracts.approval.openContract}
          </LinkButton>
        </div>
      )}
    </>
  );
}

function Leaving({ request: { verb, url, headers, body } }: { request: ServiceRequest }) {
  return (
    <>
      <p className="service-url">
        <strong>{verb}</strong> <code>{url}</code>
      </p>
      {Object.entries(headers).map(([name, value]) => (
        <p key={name} className="service-url">
          <code>
            {name}: {value}
          </code>
        </p>
      ))}
      {body !== null && body !== undefined && <pre className="event-content">{pretty(body)}</pre>}
    </>
  );
}

function Kept({ trial: { results, unread } }: { trial: ServiceTrial }) {
  const texts = t.services;
  if (unread) {
    // What is wrong in the script is told under it already.
    return unread.failure.reason === "service_script" ? null : <TroubleNote trouble={unread} />;
  }
  const [only, ...others] = results;
  if (!only) return <p className="muted">{texts.nothing}</p>;
  if (others.length > 0) {
    return (
      <>
        <p>{texts.results(results.length)}</p>
        <ul className="bullets">
          {results.map((one, index) => (
            // They may be the same, and never move.
            // oxlint-disable-next-line react/no-array-index-key
            <li key={index}>{resultText(one)}</li>
          ))}
        </ul>
      </>
    );
  }
  return (
    <dl className="details">
      {Object.entries(only).map(([name, value]) => (
        <div key={name}>
          <dt>
            <code>{name}</code>
          </dt>
          <dd>{value}</dd>
        </div>
      ))}
    </dl>
  );
}
