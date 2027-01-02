/** On the page of a record: the automations that started on it, and all that they did. */
import { useId, useState } from "react";
import type { AutomationPassage } from "../../../api/types/AutomationPassage.ts";
import type { AutomationRun } from "../../../api/types/AutomationRun.ts";
import type { AutomationRuns } from "../../../api/types/AutomationRuns.ts";
import type { ScreenAction } from "../../../api/types/ScreenAction.ts";
import { t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import { capital } from "../../../i18n/words.ts";
import { Button, Dialog, ErrorNote } from "../../../ui/controls.tsx";
import { moment } from "../../../ui/format.ts";
import { actorName } from "../../records/changes.ts";
import { useMemberNames } from "../../records/owner.tsx";
import { Made } from "../../records/Made.tsx";
import type { RecordKind } from "../../records/kind.ts";
import { useStop } from "./queries.ts";
import { byText, endText, isOpen, passageDetails, passageName, stateOf } from "./runs.ts";

export function RecordRuns({
  kind,
  shown,
  canStop,
  onMore,
  loading,
}: {
  kind: RecordKind<string>;
  shown: AutomationRuns;
  /** The record can be changed. */
  canStop: boolean;
  onMore: () => void;
  loading: boolean;
}) {
  const texts = t.automations.runs;
  const title = useId();
  const [stopped, setStopped] = useState<{ run: AutomationRun; stop: ScreenAction } | null>(null);
  const stop = useStop(kind, () => setStopped(null));
  return (
    <section className="card stack" aria-labelledby={title}>
      <h2 id={title}>{t.automations.title}</h2>
      {shown.runs.map((run, rank) => (
        <Run
          key={run.id}
          run={run}
          open={isOpen(run, rank)}
          onStop={canStop ? (stop) => setStopped({ run, stop }) : null}
        />
      ))}
      {shown.more && (
        <div>
          <Button busy={loading} onClick={onMore}>
            {texts.older}
          </Button>
        </div>
      )}
      {stopped && (
        <Dialog
          title={texts.stopThis(named(stopped.run.labels))}
          onClose={() => {
            setStopped(null);
            stop.reset();
          }}
        >
          <p>{texts.stopHelp}</p>
          <ErrorNote error={stop.error} />
          <div className="row">
            <Button
              primary
              writes
              busy={stop.isPending}
              onClick={() => stop.mutate({ stop: stopped.stop, run: stopped.run.id })}
            >
              {texts.stop}
            </Button>
            <Button
              onClick={() => {
                setStopped(null);
                stop.reset();
              }}
            >
              {t.common.cancel}
            </Button>
          </div>
        </Dialog>
      )}
    </section>
  );
}

function Run({
  run,
  open,
  onStop,
}: {
  run: AutomationRun;
  open: boolean;
  onStop: ((stop: ScreenAction) => void) | null;
}) {
  const texts = t.automations.runs;
  const name = named(run.labels);
  const why = endText(run);
  const { origin, stop } = run;
  /** From then on only whoever reads it closes it, even if it ends meanwhile. */
  const [seen, setSeen] = useState(open);
  return (
    <details
      className="automation-run"
      open={seen}
      onToggle={({ currentTarget }) => setSeen(currentTarget.open)}
    >
      <summary>
        <strong>{name}</strong>
        <span className={`run-state ${run.outcome ?? "running"}`}>{texts.states[run.outcome ?? "running"]}</span>
        <small>{moment(run.started_at)}</small>
      </summary>
      {why && <p className="error">{why}</p>}
      <ol className="run-passages" aria-label={texts.passages(name)}>
        <li>
          <time dateTime={run.started_at}>{moment(run.started_at)}</time>
          <strong>{byText(run.by)}</strong>
          <span className="run-state running">{texts.start}</span>
          <span>{origin && texts.by(actorName(origin.actor, origin.name))}</span>
        </li>
        {run.passages.map((passage) => (
          <Passage key={passage.id} passage={passage} />
        ))}
        {run.ended_at && (
          <li>
            <time dateTime={run.ended_at}>{moment(run.ended_at)}</time>
            <strong>{texts.end}</strong>
            <span className={`run-state ${run.outcome}`}>{texts.states[run.outcome!]}</span>
            <span />
          </li>
        )}
      </ol>
      {onStop && stop && (
        <div>
          <Button writes aria-label={named(stop.names)} onClick={() => onStop(stop)}>
            {texts.stop}
          </Button>
        </div>
      )}
    </details>
  );
}

function Passage({ passage }: { passage: AutomationPassage }) {
  const texts = t.automations.runs;
  const state = stateOf(passage);
  const member = useMemberNames();
  const { made } = passage;
  const at = passage.ended_at ?? passage.asked_at;
  return (
    <li>
      <time dateTime={at}>{moment(at)}</time>
      <strong>{passageName(passage)}</strong>
      <span className={`run-state ${state}`}>{texts.results[state]}</span>
      <span className="stack tight">
        {made?.target && <Made target={made.target} id={made.id} object={t.workflows.told.madeOne(capital(named(made.labels)), made.found ?? false)} />}
        {made?.target && made.archived_duplicate && (
          <Made target={made.target} id={made.archived_duplicate} object={t.duplicates.twin} />
        )}
        {made?.target &&
          made.similar?.map((id) => (
            <Made key={id} target={made.target!} id={id} object={t.duplicates.alike.made} />
          ))}
        {passageDetails(passage, member).map((detail) => (
          <span key={detail}>{detail}</span>
        ))}
      </span>
    </li>
  );
}
