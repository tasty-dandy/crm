import { useState } from "react";
import { Link, useParams } from "react-router";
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
} from "../../ui/controls.tsx";
import { saveFile } from "../../ui/files.ts";
import { moment } from "../../ui/format.ts";
import { importPath, settingsPath } from "./address.ts";
import "./imports.css";
import { IMPORTS, isUnderway, PAGE, useRefreshImports, useRefusals, useRun } from "./queries.ts";
import { doneOf, senderOf, toDoOf } from "./told.ts";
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
  return <Run key={run.data.id} run={run.data} />;
}

function Run({ run }: { run: ImportRunPage }) {
  const texts = t.imports;
  const { path } = useTenant();
  const underway = isUnderway(run);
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
        {run.stopped && (
          <p className="banner alert">
            {texts.whyStopped} {textOf(run.stopped as Reason)}
          </p>
        )}
        {run.ignored.length > 0 && <p className="banner plain">{texts.ignored(run.ignored)}</p>}
        {!underway && <Starts run={run} />}
        {!underway && run.refused > 0 && <Refused run={run} />}
        {!underway && <Actions run={run} />}
      </section>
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

function Counts({ run }: { run: ImportRunPage }) {
  const { trial: toDo, counts, undoneCounts } = t.imports;
  const said = run.trial ? toDo : counts;
  const chips =
    run.state === "undone"
      ? [
          { count: run.archived, look: "prospect", text: undoneCounts.archived(run.archived) },
          { count: run.restored, look: "primary", text: undoneCounts.restored(run.restored) },
          { count: run.kept, look: "inactive", text: undoneCounts.kept(run.kept) },
        ]
      : [
          { count: run.created, look: "customer", text: said.created(run.created) },
          { count: run.updated, look: "primary", text: said.updated(run.updated) },
          { count: run.unchanged, look: "inactive", text: said.unchanged(run.unchanged) },
          { count: run.refused, look: "grave", text: said.refused(run.refused) },
        ];
  const shown = chips.filter(({ count }) => count > 0);
  return (
    <ul className="chips">
      {shown.map(({ look, text }) => (
        <li key={look} className={`chip ${look}`}>
          {text}
        </li>
      ))}
      {shown.length === 0 && <li className="muted">{t.imports.nothingDone}</li>}
    </ul>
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

function Refused({ run }: { run: ImportRunPage }) {
  const texts = t.imports;
  const [page, setPage] = useState(0);
  const refusals = useRefusals(run, page);
  if (!refusals.data) {
    if (!refusals.error) return <Loading />;
    return <LoadFailure error={refusals.error} retry={() => void refusals.refetch()} />;
  }
  const { rows, total } = refusals.data;
  const first = page * PAGE;
  return (
    <>
      <div className="table-card import-refusals">
        <table aria-label={texts.refusedRows}>
          <thead>
            <tr>
              <th scope="col">{texts.row}</th>
              <th scope="col">{texts.wrong}</th>
            </tr>
          </thead>
          <tbody>
            {rows.map(({ number, problems }) => (
              <tr key={number}>
                <th scope="row">
                  <span className="import-row">{texts.row} </span>
                  {number}
                </th>
                <td>
                  <ul>
                    {problems.map(({ text }) => (
                      <li key={text}>{text}</li>
                    ))}
                  </ul>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {total > PAGE && (
        <div className="row">
          <Button idle={page === 0} onClick={() => setPage(page - 1)}>
            {texts.before}
          </Button>
          <span>{texts.shown(first + 1, first + rows.length, total)}</span>
          <Button idle={first + rows.length >= total} onClick={() => setPage(page + 1)}>
            {texts.after}
          </Button>
        </div>
      )}
    </>
  );
}

function Actions({ run }: { run: ImportRunPage }) {
  const texts = t.imports;
  const { path, perform } = useTenant();
  const refresh = useRefreshImports();
  const [undoing, setUndoing] = useState(false);
  const actionOf = (key: ImportRunAction) => run.actions.find((one) => one.key === key);
  const [download, start, undo] = [actionOf("download"), actionOf("import"), actionOf("undo")];
  const importing = useAction({
    mutationFn: () => perform<ImportRunPage>(start!, "POST", `${IMPORTS}/runs/${run.id}/import`),
    onSuccess: refresh,
  });
  const saving = useAction({
    mutationFn: () => {
      const file = { file: true };
      const address = `${IMPORTS}/runs/${run.id}/refusals/file`;
      return perform<Blob>(download!, "GET", address, undefined, file);
    },
    onSuccess: (file) => saveFile(file, `${run.file.replace(/\.\w+$/, "")} - ${texts.refusedFile}.xlsx`),
  });
  const offText = (off: object | null | undefined) => off && textOf(off as Reason);
  const why = offText(start?.off) ?? offText(download?.off);
  return (
    <>
      <ErrorNote error={importing.error ?? saving.error} />
      {why && <p className="muted">{why}</p>}
      <div className="row end">
        {run.trial && (
          <Link className="button" to={path(settingsPath(run.import_id))}>
            {texts.backToSettings}
          </Link>
        )}
        {download && (
          <Button
            idle={Boolean(download.off)}
            busy={saving.isPending}
            onClick={() => saving.mutate()}
          >
            {ownName(download.names)}
          </Button>
        )}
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
      {run.refused > 0 && !download?.off && <p className="muted">{texts.correct(run.refused)}</p>}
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
