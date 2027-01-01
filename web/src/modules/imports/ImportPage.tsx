import { useState } from "react";
import { Link, useNavigate, useParams } from "react-router";
import type { ImportDetail } from "../../api/types/ImportDetail.ts";
import type { ImportRunDetail } from "../../api/types/ImportRunDetail.ts";
import { useAction } from "../../api/useAction.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { textOf } from "../../i18n/messages.ts";
import { ownName } from "../../i18n/names.ts";
import type { Reason } from "../../i18n/words.ts";
import { CopyField } from "../../ui/CopyField.tsx";
import {
  BackLink,
  Button,
  Dialog,
  ErrorNote,
  LinkButton,
  LoadFailure,
  Loading,
  Opener,
  usePageTitle,
} from "../../ui/controls.tsx";
import { moment } from "../../ui/format.ts";
import { IMPORTS_PATH, refusalsPath, runPath, settingsPath } from "./address.ts";
import "./imports.css";
import { Again } from "./ImportsPage.tsx";
import { ADDRESS, IMPORTS, isUnderway, useImport, useRefreshImports } from "./queries.ts";
import { doneBy, refusedBy, resultOf, senderOf } from "./told.ts";
import { Undo } from "./Undo.tsx";

export function ImportPage() {
  const { id } = useParams();
  const one = useImport(id!);
  usePageTitle(one.data?.name ?? t.imports.title);
  if (!one.data) {
    if (!one.error) return <Loading />;
    return <LoadFailure error={one.error} retry={() => void one.refetch()} />;
  }
  return <Import key={one.data.id} one={one.data} />;
}

function Import({ one }: { one: ImportDetail }) {
  const texts = t.imports;
  const { path } = useTenant();
  const [refused, setRefused] = useState<string | null>(null);
  const [removing, setRemoving] = useState(false);
  const edit = one.actions.find(({ key }) => key === "edit");
  const remove = one.actions.find(({ key }) => key === "remove");
  return (
    <div className="stack">
      <BackLink to={path(IMPORTS_PATH)}>{texts.title}</BackLink>
      <div className="row apart">
        <div>
          <h1>{one.name}</h1>
          <p className="muted">
            {texts.fills}
            {t.common.colon}
            {one.plurals ? ownName(one.plurals) : one.object}
          </p>
        </div>
        <div className="row">
          {remove && !remove.off && (
            <Button danger writes onClick={() => setRemoving(true)}>
              {ownName(remove.names)}
            </Button>
          )}
          {edit && !edit.off && (
            <LinkButton writes to={path(settingsPath(one.id))}>
              {ownName(edit.names)}
            </LinkButton>
          )}
          <Again one={one} primary onStart={() => setRefused(null)} onRefused={setRefused} />
        </div>
      </div>
      {one.trouble && <p className="banner alert">{textOf(one.trouble as Reason)}</p>}
      {refused && (
        <p className="banner alert" role="alert">
          {refused}
        </p>
      )}
      <section className="stack tight">
        <h2>{texts.done}</h2>
        {one.runs.length > 0 ? (
          <Runs runs={one.runs} />
        ) : (
          <p className="card muted">{texts.nothingYet}</p>
        )}
      </section>
      <Address address={one.key} />
      {removing && <Removing one={one} onClose={() => setRemoving(false)} />}
    </div>
  );
}

function Runs({ runs }: { runs: ImportRunDetail[] }) {
  const texts = t.imports;
  const { path } = useTenant();
  const [undoing, setUndoing] = useState<ImportRunDetail | null>(null);
  return (
    <>
      <div className="card table-card">
        <table aria-label={texts.done}>
          <thead>
            <tr>
              <th scope="col">{texts.when}</th>
              <th scope="col">{texts.file}</th>
              <th scope="col">{texts.by}</th>
              <th scope="col">{texts.result}</th>
              <th scope="col">
                <span className="visually-hidden">{t.common.actions}</span>
              </th>
            </tr>
          </thead>
          <tbody>
            {runs.map((run) => {
              const undo = run.actions.find(({ key }) => key === "undo");
              return (
                <tr key={run.id} className="opens">
                  <th scope="row">
                    <Opener to={path(runPath(run.id))}>{moment(run.at)}</Opener>
                  </th>
                  <td data-label={texts.file}>{run.file || texts.unnamed}</td>
                  <td data-label={texts.by}>{senderOf(run)}</td>
                  <td data-label={texts.result}>
                    {isUnderway(run) ? texts.underway : <Result run={run} />}{" "}
                    {run.state === "undone" && (
                      <span className="chip inactive">{texts.undone}</span>
                    )}
                    {run.stopped && <span className="chip to-change">{texts.stopped}</span>}
                  </td>
                  <td className="actions">
                    {undo && !undo.off && (
                      <Button danger writes onClick={() => setUndoing(run)}>
                        {ownName(undo.names)}
                      </Button>
                    )}
                    {undo?.off?.reason === "not_last_run" && (
                      <small className="muted">{t.reasons.not_last_run}</small>
                    )}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
      <p className="muted">{texts.undoHelp}</p>
      {undoing && <Undo run={undoing} onClose={() => setUndoing(null)} />}
    </>
  );
}

/** What a file did. The rows that it refused are one click away. */
function Result({ run }: { run: ImportRunDetail }) {
  const { path } = useTenant();
  const refused = refusedBy(run);
  if (!refused) return resultOf(run);
  return (
    <>
      {doneBy(run).map((part) => `${part}, `)}
      <Link className="link" to={path(refusalsPath(run.id))}>
        {refused}
      </Link>
    </>
  );
}

/** Where a program sends its files. */
function Address({ address }: { address: string }) {
  const texts = t.imports.api;
  return (
    <section className="card stack tight">
      <h2>{texts.title}</h2>
      <CopyField
        label={texts.address}
        value={`${window.location.origin}/api${ADDRESS}/${address}`}
      />
      <p className="muted">{texts.who}</p>
      <div className="import-ways">
        <div>
          <h3>{texts.usual}</h3>
          <p>{texts.usualHelp}</p>
        </div>
        <div>
          <h3>{texts.trial}</h3>
          <p>{texts.trialHelp}</p>
          <code>?trial=true</code>
        </div>
      </div>
      <p>
        <a className="link" href="/api/v1/openapi.json" target="_blank" rel="noreferrer">
          {texts.contract}
        </a>
      </p>
    </section>
  );
}

function Removing({ one, onClose }: { one: ImportDetail; onClose: () => void }) {
  const texts = t.imports;
  const { path, perform } = useTenant();
  const navigate = useNavigate();
  const refresh = useRefreshImports();
  const action = one.actions.find(({ key }) => key === "remove")!;
  const remove = useAction({
    mutationFn: () => perform<void>(action, "DELETE", `${IMPORTS}/${one.id}`),
    onDone: () => {
      void navigate(path(IMPORTS_PATH), { replace: true });
      void refresh();
    },
  });
  return (
    <Dialog title={texts.removing(one.name)} onClose={onClose}>
      <p>{texts.removeHelp}</p>
      <ErrorNote error={remove.error} />
      <div className="row end">
        <Button onClick={onClose}>{t.common.cancel}</Button>
        <Button danger primary busy={remove.isPending} onClick={() => remove.mutate()}>
          {ownName(action.names)}
        </Button>
      </div>
    </Dialog>
  );
}
