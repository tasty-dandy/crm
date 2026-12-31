/** On the page of a workflow: its versions that records follow now, and which records. */
import { useContext, useId, useState } from "react";
import { Link } from "react-router";
import type { StructureTable } from "../../api/types/StructureTable.ts";
import type { Workflow } from "../../api/types/Workflow.ts";
import type { WorkflowVersion } from "../../api/types/WorkflowVersion.ts";
import { Modules } from "../../core/module.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { Button, Dialog, ErrorNote, LoadFailure, Loading } from "../../ui/controls.tsx";
import { moment } from "../../ui/format.ts";
import { useFollowers, useVersions } from "./queries.ts";
import { recordsText } from "./words.ts";

type Table = StructureTable | undefined;
/** One that records follow, or followed. */
type Followed = WorkflowVersion & { id: string };

export function Versions({ workflow, table }: { workflow: Workflow; table: Table }) {
  const texts = t.workflows.versions;
  const title = useId();
  const versions = useVersions(workflow.id);
  const [shown, setShown] = useState<Followed | null>(null);
  if (!versions.data) {
    if (!versions.error) return <Loading />;
    return <LoadFailure error={versions.error} retry={() => void versions.refetch()} />;
  }
  return (
    <section className="stack tight" aria-labelledby={title}>
      <h2 id={title}>{texts.title}</h2>
      <div className="card table-card scroll workflow-versions">
        <table aria-labelledby={title}>
          <thead>
            <tr>
              <th scope="col">{texts.version}</th>
              <th scope="col">{t.workflows.steps}</th>
              <th scope="col">{texts.state}</th>
              <th scope="col">{t.workflows.inProgress}</th>
            </tr>
          </thead>
          <tbody>
            {versions.data.map((one) => (
              <tr key={one.id ?? "current"}>
                <th scope="row">{texts.number(one.version)}</th>
                <td>{one.steps.map(named).join(", ")}</td>
                <td>{one.is_current ? texts.current : texts.ending}</td>
                <td>
                  <Count version={one} table={table} onOpen={setShown} />
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <p className="muted">{versions.data.length > 1 ? texts.endingHelp : texts.alone}</p>
      {shown && (
        <Followers
          version={shown}
          object={workflow.object}
          table={table}
          onClose={() => setShown(null)}
        />
      )}
    </section>
  );
}

function Count({
  version,
  table,
  onOpen,
}: {
  version: WorkflowVersion;
  table: Table;
  onOpen: (version: Followed) => void;
}) {
  const { id, records } = version;
  if (!records) return <span className="muted">{t.workflows.notSeen}</span>;
  const text = recordsText(records.all, table);
  if (!id || records.all === 0) return <span className="muted">{text}</span>;
  return (
    <button
      type="button"
      className="link"
      aria-label={t.workflows.onVersion(version.version, text)}
      onClick={() => onOpen({ ...version, id })}
    >
      {text}
    </button>
  );
}

/** Only those that the person sees. */
function Followers({
  version,
  object,
  table,
  onClose,
}: {
  version: Followed;
  object: string;
  table: Table;
  onClose: () => void;
}) {
  const texts = t.workflows.versions;
  const { path } = useTenant();
  const pathOf = useContext(Modules)
    .map(({ objects }) => objects?.[object])
    .find(Boolean)?.path;
  const followers = useFollowers(version.id);
  const records = followers.data?.pages.flatMap((page) => page.records);
  const { all, hidden } = version.records!;
  return (
    <Dialog
      title={t.workflows.onVersion(version.version, recordsText(all, table))}
      onClose={onClose}
    >
      {records ? (
        <>
          {records.length > 0 && (
            <ul className="workflow-followers">
              {records.map(({ instance, id, name, step, entered_at }) => (
                <li key={instance}>
                  {pathOf ? <Link to={path(pathOf(id))}>{name}</Link> : <strong>{name}</strong>}
                  <span className="muted">{texts.at(named(step), moment(entered_at))}</span>
                </li>
              ))}
            </ul>
          )}
          {hidden > 0 && <p className="muted">{t.workflows.records.hidden(hidden)}</p>}
          <ErrorNote error={followers.error} />
        </>
      ) : followers.error ? (
        <LoadFailure error={followers.error} retry={() => void followers.refetch()} />
      ) : (
        <Loading />
      )}
      <div className="row">
        {followers.hasNextPage && (
          <Button busy={followers.isFetchingNextPage} onClick={() => void followers.fetchNextPage()}>
            {texts.more}
          </Button>
        )}
        <Button onClick={onClose}>{t.common.close}</Button>
      </div>
    </Dialog>
  );
}
