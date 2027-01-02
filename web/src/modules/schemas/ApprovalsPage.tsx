/** The changes that wait for the person, on any record. */
import { useContext } from "react";
import type { WaitingChange } from "../../api/types/WaitingChange.ts";
import { Modules } from "../../core/module.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { LoadFailure, Loading, Opener, usePageTitle } from "../../ui/controls.tsx";
import { moment } from "../../ui/format.ts";
import { Answers, authorOf, Proposed } from "./Pending.tsx";
import { useApprovals, useSchemas } from "./queries.ts";
import type { ExtendedSchema } from "./schema.ts";

export function ApprovalsPage() {
  const words = t.schemas.approvals;
  const approvals = useApprovals();
  const schemas = useSchemas();
  usePageTitle(words.title);
  const error = approvals.error ?? schemas.error;
  return (
    <div className="stack">
      <h1>{words.title}</h1>
      {approvals.data && schemas.data ? (
        approvals.data.changes.length === 0 ? (
          <div className="card centered">
            <h2>{words.nothing}</h2>
            <p className="muted">{words.nothingHelp}</p>
          </div>
        ) : (
          <div className="card table-card">
            <table>
              <thead>
                <tr>
                  <th scope="col">{words.record}</th>
                  <th scope="col">{words.change}</th>
                  <th scope="col">{words.askedBy}</th>
                  <th scope="col">
                    <span className="visually-hidden">{t.common.actions}</span>
                  </th>
                </tr>
              </thead>
              <tbody>
                {approvals.data.changes.map((change) => (
                  <Line key={change.id} change={change} schemas={schemas.data} />
                ))}
              </tbody>
            </table>
          </div>
        )
      ) : error ? (
        <LoadFailure
          error={error}
          retry={() => {
            void approvals.refetch();
            void schemas.refetch();
          }}
        />
      ) : (
        <Loading />
      )}
    </div>
  );
}

function Line({ change, schemas }: { change: WaitingChange; schemas: ExtendedSchema[] }) {
  const { path } = useTenant();
  const modules = useContext(Modules);
  const words = t.schemas.approvals;
  const look = modules.map(({ objects }) => objects?.[change.object]).find(Boolean);
  const fields = schemas.flatMap((schema) => schema.fields);
  const to = look?.path?.(change.record);
  return (
    <tr className={to === undefined ? undefined : "opens"}>
      <th scope="row">
        {to === undefined ? change.name : <Opener to={path(to)}>{change.name}</Opener>}
      </th>
      <td data-label={words.change}>
        <div className="proposed">
          {change.part && <span className="muted">{named(change.part)}</span>}
          {change.values.map((value) => {
            const field = fields.find(({ id }) => id === value.field);
            return (
              field && (
                <span key={field.id}>
                  {named(field.labels)}
                  {t.common.colon}
                  <Proposed {...{ change, value, field, schemas }} history={[change.object]} />
                </span>
              )
            );
          })}
        </div>
      </td>
      <td data-label={words.askedBy}>
        {authorOf(change)} · {moment(change.asked_at)}
      </td>
      <td>
        <Answers change={change} />
      </td>
    </tr>
  );
}
