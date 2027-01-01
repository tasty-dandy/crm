/** The automations of a module in a table. */
import { Link, useLocation, useSearchParams } from "react-router";
import { useTenant } from "../../../core/tenant.ts";
import { UnknownPage } from "../../../core/TenantShell.tsx";
import { culture, t } from "../../../i18n/index.ts";
import { named, ownName } from "../../../i18n/names.ts";
import { number } from "../../../i18n/words.ts";
import { LinkButton, LoadFailure, Loading, usePageTitle } from "../../../ui/controls.tsx";
import { useKnown } from "../../guards/queries.ts";
import { Layout } from "../../schemas/objects/Layout.tsx";
import { objectsOf } from "../../schemas/objects/model.ts";
import { ModuleSide } from "../../schemas/objects/ModuleSide.tsx";
import { useBuilding } from "../../widgets/arrange/queries.ts";
import { MODULE } from "../../widgets/roundTrip.ts";
import { useWorkflowEvents } from "../queries.ts";
import { startText } from "../words.ts";
import { automationPath, newAutomationPath } from "./address.ts";
import { draftOf } from "./draft.ts";
import { useAutomations } from "./queries.ts";
import "../../widgets/build/build.css";

export function AutomationList() {
  const [params] = useSearchParams();
  const { pathname } = useLocation();
  const { tenant, can, path } = useTenant();
  const texts = t.automations;
  usePageTitle(texts.itsAutomations);
  const [building, automations, events] = [useBuilding(), useAutomations(), useWorkflowEvents()];
  const values = useKnown();
  if (!building.data || !automations.data || !events.data || !values.data) {
    const error = building.error ?? automations.error ?? events.error ?? values.error;
    const again = () =>
      void Promise.all([building.refetch(), automations.refetch(), events.refetch(), values.refetch()]);
    return error ? <LoadFailure error={error} retry={again} /> : <Loading />;
  }
  const { data } = building;
  const module = data.modules.find(({ key }) => key === params.get(MODULE));
  if (!module) return <UnknownPage />;
  const known = { events: events.data, guards: data.guards, values: values.data };
  const objects = objectsOf(data.structure);
  const its = automations.data
    .filter((one) => one.module === module.key)
    .toSorted((a, b) => named(a.labels).localeCompare(named(b.labels), culture));
  return (
    <Layout
      side={<ModuleSide structure={data.structure} modules={data.modules} module={module.key} />}
      path={pathname}
    >
      <div className="building stack">
        <div className="row apart">
          <h2>{texts.itsAutomations}</h2>
          {can("schemas.create_modules") && !tenant.settings_locked && (
            <LinkButton primary to={path(newAutomationPath(module.key))}>
              {texts.create}
            </LinkButton>
          )}
        </div>
        {its.length === 0 ? (
          <p className="card">
            {texts.none} {texts.intro}
          </p>
        ) : (
          <div className="card table-card">
            <table>
              <thead>
                <tr>
                  <th scope="col">{t.common.name}</th>
                  <th scope="col">{texts.about}</th>
                  <th scope="col">{t.workflows.startsWhen}</th>
                  <th scope="col">{texts.boxes}</th>
                </tr>
              </thead>
              <tbody>
                {its.map((one) => {
                  const table = objects.find(({ object }) => object === one.object);
                  const { starts, boxes } = draftOf(one);
                  return (
                    <tr key={one.id}>
                      <th scope="row">
                        <Link className="link" to={path(automationPath(one.id))}>
                          {named(one.labels)}
                        </Link>
                      </th>
                      <td data-label={texts.about}>{table ? ownName(table.one) : one.object}</td>
                      <td data-label={t.workflows.startsWhen}>
                        {starts.length === 0 && texts.noStartShort}
                        <ul>
                          {starts.map(({ id, ...start }) => (
                            <li key={id}>{startText(known, start)}</li>
                          ))}
                        </ul>
                      </td>
                      <td data-label={texts.boxes}>{number(boxes.length)}</td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        )}
      </div>
    </Layout>
  );
}
