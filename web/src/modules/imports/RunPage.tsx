import { useState } from "react";
import { Link, useLocation, useNavigate, useParams } from "react-router";
import type { ImportRunAction } from "../../api/types/ImportRunAction.ts";
import type { ImportRunPage } from "../../api/types/ImportRunPage.ts";
import { useAction } from "../../api/useAction.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { textOf } from "../../i18n/messages.ts";
import { named, ownName } from "../../i18n/names.ts";
import type { Reason } from "../../i18n/words.ts";
import {
  BackLink,
  Button,
  ErrorNote,
  LoadFailure,
  Loading,
  usePageTitle,
  useUnsavedChanges,
} from "../../ui/controls.tsx";
import { moment } from "../../ui/format.ts";
import { Alike } from "./Alike.tsx";
import { ALIKE, importPath, settingsPath, settingsWith } from "./address.ts";
import "./imports.css";
import { Preview, usePreview } from "./Preview.tsx";
import { IMPORTS, isUnderway, useRefreshImports, useRun } from "./queries.ts";
import { Download, NOTHING_KEPT, Refusals } from "./Refusals.tsx";
import { doneOf, type Previewed, senderOf, toDoOf } from "./told.ts";
import { Undo } from "./Undo.tsx";

/** A file that was sent: what it would do, then what it did. */
export function RunPage() {
  const { id } = useParams();
  const run = useRun(id!);
  usePageTitle(run.data?.import_name ?? t.imports.title);
  if (!run.data) {
    if (!run.error) return <Loading />;
    return <LoadFailure error={run.error} retry={() => void run.refetch()} />;
  }
  // Once it is imported, what was said of its trial goes.
  return <Run key={`${run.data.id} ${run.data.trial}`} run={run.data} />;
}

function Run({ run }: { run: ImportRunPage }) {
  const texts = t.imports;
  const { path } = useTenant();
  const underway = isUnderway(run);
  const { shown } = usePreview();
  const [kept, setKept] = useState(NOTHING_KEPT);
  const leaving = useUnsavedChanges(Object.keys(kept.drafts).length > 0, null);
  return (
    <div className="stack">
      <BackLink to={path(importPath(run.import_id))}>{run.import_name}</BackLink>
      <div>
        <h1>{run.trial ? texts.trying : run.state === "undone" ? texts.wasUndone : texts.did}</h1>
        <p className="muted">
          {run.trial ? texts.nothingSaved : texts.sentBy(moment(run.at), senderOf(run))}
        </p>
      </div>
      <section className="card stack tight">
        <h2>{texts.fileOf(run.file || texts.unnamed, run.total)}</h2>
        <div aria-live="polite" className="stack tight">
          {underway ? <Progress run={run} /> : <Counts run={run} />}
        </div>
        {/* As soon as some rows were tried: outside of what is read aloud at each change. */}
        {underway && run.trial && doneOf(run) > 0 && <Counts run={run} />}
        {run.stopped && (
          <p className="banner alert">
            {texts.whyStopped} {textOf(run.stopped as Reason)}
          </p>
        )}
        {run.ignored.length > 0 && <p className="banner plain">{texts.ignored(run.ignored)}</p>}
        {!underway && <Starts run={run} />}
        {!underway && run.retried > 0 && <Retried run={run} />}
        {!underway ? <Actions run={run} /> : run.trial && <ToSettings run={run} />}
      </section>
      {run.trial && shown && <Preview run={run} shown={shown} />}
      <output className={kept.told ? "banner good" : "visually-hidden"}>{kept.told}</output>
      {!underway && run.alike_rows.waiting + run.alike_rows.others > 0 && (
        <Alike run={run} onTold={(told) => setKept((kept) => ({ ...kept, told }))} />
      )}
      {!underway && run.refused + (run.trial ? 0 : run.abandoned) > 0 && (
        <Refusals run={run} kept={kept} onKeep={setKept} />
      )}
      {leaving.dialog}
      {run.left.length > 0 && <Left run={run} />}
    </div>
  );
}

function Progress({ run }: { run: ImportRunPage }) {
  const texts = t.imports;
  const [done, all] = [doneOf(run), toDoOf(run)];
  return (
    <>
      <progress className="import-progress" max={all} value={done} aria-label={texts.underway} />
      <p>{texts.progress(done, all)}</p>
      <p className="muted">{texts.canLeave}</p>
    </>
  );
}

interface Count {
  count: number;
  look: string;
  text: string;
  /** Of a trial: the records that this number opens. */
  opens?: Previewed;
}

/** Each number of a trial opens the records that it counts. */
function Counts({ run }: { run: ImportRunPage }) {
  const { counts, trial: toDo, undoneCounts, preview } = t.imports;
  const { shown, look: lookAt } = usePreview();
  const said = run.trial ? toDo : counts;
  const opens = (one: Previewed) => (run.trial ? { opens: one } : {});
  const { waiting } = run.alike_rows;
  const chips: Count[] =
    run.state === "undone"
      ? [
          { count: run.archived, look: "prospect", text: undoneCounts.archived(run.archived) },
          { count: run.restored, look: "primary", text: undoneCounts.restored(run.restored) },
          { count: run.kept, look: "inactive", text: undoneCounts.kept(run.kept) },
          { count: run.abandoned, look: "to-change", text: counts.abandoned(run.abandoned) },
        ]
      : [
          { count: run.created, look: "customer", text: said.created(run.created), ...opens("created") },
          { count: run.updated, look: "primary", text: said.updated(run.updated), ...opens("updated") },
          {
            count: run.unchanged,
            look: "inactive",
            text: said.unchanged(run.unchanged),
            ...opens("unchanged"),
          },
          { count: waiting, look: "prospect", text: counts.alike(waiting) },
          { count: run.refused, look: "grave", text: counts.refused(run.refused) },
          {
            count: run.abandoned,
            look: "to-change",
            text: (run.trial ? toDo : counts).abandoned(run.abandoned),
          },
        ];
  const some = chips.filter(({ count }) => count > 0);
  return (
    <>
      <ul className="chips">
        {some.map(({ look, text, opens: one }) => (
          <li key={look} className={one ? undefined : `chip ${look}`}>
            {one ? (
              <button
                type="button"
                className={`chip import-open ${look}`}
                aria-expanded={shown === one}
                aria-label={preview.open(text)}
                onClick={() =>
                  lookAt({ apercu: shown === one ? null : one, champ: null, mot: null })
                }
              >
                {text}
              </button>
            ) : (
              text
            )}
          </li>
        ))}
        {some.length === 0 && <li className="muted">{t.imports.nothingDone}</li>}
      </ul>
      {some.some((one) => one.opens) && <p className="muted">{preview.help}</p>}
    </>
  );
}

/** What came of the last time that refused rows were tried again, all together. */
function Retried({ run }: { run: ImportRunPage }) {
  const texts = t.imports.refusals;
  const { retried_entered: entered, retried_refused: refused, retry_stopped: stopped } = run;
  const aside = run.retried_alike;
  const when = run.retried_at ? moment(run.retried_at) : "";
  return (
    <p className={`banner ${stopped ? "alert" : "plain"}`}>
      <span>
        {texts.retried(when, run.retried_by ?? t.imports.someone)}
        {t.common.colon}
        <strong>{texts.entered(entered)}</strong>
        {refused > 0 && `, ${texts.stillRefused(refused)}`}
        {aside > 0 && `, ${t.imports.counts.alike(aside)}`}.
        {stopped && ` ${t.imports.whyStopped} ${textOf(stopped as Reason)}`}
      </span>
    </p>
  );
}

/** What is going to start by itself, if its rows are imported. */
function Starts({ run }: { run: ImportRunPage }) {
  const texts = t.imports.starts;
  if (!run.trial || run.created + run.updated === 0) return null;
  if (run.starts.length === 0) return <p className="muted">{texts.none}</p>;
  return (
    <div className="banner warm">
      <div>
        <strong>{texts.title}</strong>
        <ul>
          {run.starts.map(({ labels, automation, count, at_most: atMost }, index) => (
            <li key={index}>
              {(automation ? texts.automation : texts.workflow)(named(labels), count, atMost)}
            </li>
          ))}
        </ul>
      </div>
    </div>
  );
}

/** With the file of the trial, for whoever sent it. */
function BackToSettings({ run }: { run: ImportRunPage }) {
  const { path } = useTenant();
  const again = run.actions.find(({ key }) => key === "again");
  const to = again && !again.off ? settingsWith(run.import_id, run.id) : settingsPath(run.import_id);
  return (
    <Link className="button" to={path(to)}>
      {t.imports.backToSettings}
    </Link>
  );
}

/** A column that is wrong shows from the first rows: no need to wait for the others. */
const ToSettings = ({ run }: { run: ImportRunPage }) => (
  <div className="row end">
    <BackToSettings run={run} />
  </div>
);

function Actions({ run }: { run: ImportRunPage }) {
  const texts = t.imports;
  const { perform } = useTenant();
  const { search } = useLocation();
  const navigate = useNavigate();
  const refresh = useRefreshImports();
  const [undoing, setUndoing] = useState(false);
  const actionOf = (key: ImportRunAction) => run.actions.find((one) => one.key === key);
  // Once it is imported, that of its refused rows is beside them.
  const download = run.trial ? actionOf("download") : undefined;
  const [start, undo, again] = [actionOf("import"), actionOf("undo"), actionOf("again")];
  const importing = useAction({
    mutationFn: () => perform<ImportRunPage>(start!, "POST", `${IMPORTS}/runs/${run.id}/import`),
    onSuccess: () => {
      // What was looked at in the trial is not there any more.
      navigate({ search: "" }, { replace: true, preventScrollReset: true });
      return refresh();
    },
  });
  const trying = useAction({
    mutationFn: () => perform<ImportRunPage>(again!, "POST", `${IMPORTS}/runs/${run.id}/again`),
    onSuccess: refresh,
  });
  const isOld = (start?.off as Reason | null)?.reason === "import_changed";
  const offText = (off: object | null | undefined) => off && textOf(off as Reason);
  const why = offText(start?.off) ?? offText(download?.off);
  return (
    <>
      <ErrorNote error={importing.error ?? trying.error} />
      {run.changed_since > 0 && (
        <p className="banner warm">{texts.preview.changedCount(run.changed_since)}</p>
      )}
      {run.trial && run.alike_rows.waiting > 0 && (
        <p className="banner warm">
          <span>
            {texts.alike.before(run.alike_rows.waiting)}{" "}
            <Link className="link" to={{ search, hash: ALIKE }} replace preventScrollReset>
              {texts.alike.goTo}
            </Link>
          </span>
        </p>
      )}
      {why && <p className="muted">{why}</p>}
      {run.trial && run.people && <p className="banner info">{texts.anonymised}</p>}
      <div className="row end">
        {run.trial && <BackToSettings run={run} />}
        {again && (isOld || run.changed_since > 0 || run.stopped) && (
          <Button
            writes
            idle={Boolean(again.off)}
            busy={trying.isPending}
            onClick={() => trying.mutate()}
          >
            {ownName(again.names)}
          </Button>
        )}
        {download && <Download run={run} action={download} />}
        {undo && !undo.off && (
          <Button danger writes onClick={() => setUndoing(true)}>
            {ownName(undo.names)}
          </Button>
        )}
        {start && (
          <Button
            primary
            writes
            idle={Boolean(start.off)}
            busy={importing.isPending}
            onClick={() => importing.mutate()}
          >
            {ownName(start.names)}
          </Button>
        )}
      </div>
      {download && !download.off && <p className="muted">{texts.correct(run.refused)}</p>}
      {undoing && <Undo run={run} onClose={() => setUndoing(false)} />}
    </>
  );
}

/** What undoing it did not touch. */
function Left({ run }: { run: ImportRunPage }) {
  const texts = t.imports;
  return (
    <section className="card stack tight">
      <h2>{texts.leftAlone}</h2>
      <ul className="import-names">
        {run.left.map(({ record, why }, index) => (
          <li key={index}>
            <strong>{record?.name ?? texts.hiddenRecord}</strong>
            {t.common.colon}
            {why}
          </li>
        ))}
      </ul>
      {run.kept > run.left.length && (
        <p className="muted">{texts.undoing.others(run.kept - run.left.length)}</p>
      )}
    </section>
  );
}
