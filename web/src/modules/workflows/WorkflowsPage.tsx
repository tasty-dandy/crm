/** The workflows of a module in a table, with the records that follow them. */
import { Link, useLocation, useSearchParams } from "react-router";
import type { WorkflowDetail } from "../../api/types/WorkflowDetail.ts";
import { useTenant } from "../../core/tenant.ts";
import { UnknownPage } from "../../core/TenantShell.tsx";
import { culture, t } from "../../i18n/index.ts";
import { named, ownName } from "../../i18n/names.ts";
import { number } from "../../i18n/words.ts";
import { LinkButton, LoadFailure, Loading, usePageTitle } from "../../ui/controls.tsx";
import { Layout } from "../schemas/objects/Layout.tsx";
import { objectsOf } from "../schemas/objects/model.ts";
import { type Building, useBuilding } from "../widgets/arrange/queries.ts";
import { MODULE } from "../widgets/roundTrip.ts";
import { newWorkflowPath, workflowPath } from "./address.ts";
import { ModuleSide } from "../schemas/objects/ModuleSide.tsx";
import { useWorkflowEvents, useWorkflows } from "./queries.ts";
import { useKnown } from "../guards/queries.ts";
import { draftOf } from "./draft.ts";
import { type Known, recordsText, startText } from "./words.ts";
import "../widgets/build/build.css";

export function WorkflowList() {
  const [params] = useSearchParams();
  const { pathname } = useLocation();
  const { tenant, can, path } = useTenant();
  usePageTitle(t.workflows.itsWorkflows);
  const [building, workflows, events] = [useBuilding(), useWorkflows(), useWorkflowEvents()];
  const values = useKnown();
  if (!building.data || !workflows.data || !events.data || !values.data) {
    const error = building.error ?? workflows.error ?? events.error ?? values.error;
    const again = () =>
      void Promise.all([building.refetch(), workflows.refetch(), events.refetch(), values.refetch()]);
    return error ? <LoadFailure error={error} retry={again} /> : <Loading />;
  }
  const { data } = building;
  const module = data.modules.find(({ key }) => key === params.get(MODULE));
  if (!module) return <UnknownPage />;
  const its = workflows.data
    .filter((one) => one.module === module.key)
    .toSorted((a, b) => named(a.labels).localeCompare(named(b.labels), culture));
  return (
    <Layout
      side={
        <ModuleSide structure={data.structure} modules={data.modules} module={module.key} />
      }
      path={pathname}
    >
      <div className="building stack">
        <div className="row apart">
          <h2>{t.workflows.itsWorkflows}</h2>
          {can("schemas.create_modules") && !tenant.settings_locked && (
            <LinkButton primary to={path(newWorkflowPath(module.key))}>
              {t.workflows.create}
            </LinkButton>
          )}
        </div>
        {its.length === 0 ? (
          <p className="card">
            {t.workflows.none} {t.workflows.intro}
          </p>
        ) : (
          <Table workflows={its} data={data} known={{ events: events.data, guards: data.guards, values: values.data }} />
        )}
      </div>
    </Layout>
  );
}

function Table({
  workflows,
  data,
  known,
}: {
  workflows: WorkflowDetail[];
  data: Building;
  known: Known;
}) {
  const { path } = useTenant();
  const objects = objectsOf(data.structure);
  const texts = t.workflows;
  return (
    <div className="card table-card">
      <table>
        <thead>
          <tr>
            <th scope="col">{t.common.name}</th>
            <th scope="col">{texts.about}</th>
            <th scope="col">{texts.startsWhen}</th>
            <th scope="col">{texts.steps}</th>
            <th scope="col">{texts.inProgress}</th>
          </tr>
        </thead>
        <tbody>
          {workflows.map(({ id, labels, object, definition, in_progress }) => {
            const table = objects.find((one) => one.object === object);
            const total = in_progress?.reduce((sum, { records }) => sum + records, 0);
            return (
              <tr key={id}>
                <th scope="row">
                  <Link className="link" to={path(workflowPath(id))}>
                    {named(labels)}
                  </Link>
                </th>
                <td data-label={texts.about}>{table ? ownName(table.one) : object}</td>
                <td data-label={texts.startsWhen}>
                  <ul>
                    {draftOf({ labels, definition }).starts.map(({ id, ...start }) => (
                      <li key={id}>{startText(known, start)}</li>
                    ))}
                  </ul>
                </td>
                <td data-label={texts.steps}>{number(definition.steps.length)}</td>
                <td data-label={texts.inProgress}>
                  {total === undefined ? texts.notSeen : recordsText(total, table)}
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
