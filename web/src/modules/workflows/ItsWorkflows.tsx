import { NavLink } from "react-router";
import { useTenant } from "../../core/tenant.ts";
import { culture, t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { ErrorNote } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { itsWorkflowsPath, newWorkflowPath, workflowPath } from "./address.ts";
import { useWorkflows } from "./queries.ts";

/** In « Modules »: the workflows that one of them has. */
export function ItsWorkflows({ module }: { module: string }) {
  const { tenant, path, can } = useTenant();
  const { data, error } = useWorkflows();
  const workflows = (data ?? [])
    .filter((workflow) => workflow.module === module)
    .toSorted((a, b) => named(a.labels).localeCompare(named(b.labels), culture));
  return (
    <nav aria-label={t.workflows.itsWorkflows} className="objects-lists">
      <h2>{t.workflows.itsWorkflows}</h2>
      <ErrorNote error={error} />
      {data && workflows.length === 0 && (
        <p className="muted">
          {t.workflows.none} {t.workflows.intro}
        </p>
      )}
      <ul>
        {workflows.map(({ id, labels }) => (
          <li key={id}>
            <NavLink to={path(workflowPath(id))}>{named(labels)}</NavLink>
          </li>
        ))}
        {workflows.length > 0 && (
          <li key="*">
            <NavLink end to={path(itsWorkflowsPath(module))}>
              {t.workflows.seeAll}
            </NavLink>
          </li>
        )}
        {can("schemas.create_modules") && !tenant.settings_locked && (
          <li key="+">
            <NavLink className="objects-add" to={path(newWorkflowPath(module))}>
              <Icon name="plus" size={16} /> {t.workflows.create}
            </NavLink>
          </li>
        )}
      </ul>
    </nav>
  );
}
