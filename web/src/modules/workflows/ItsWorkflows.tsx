import { useTenant } from "../../core/tenant.ts";
import { culture, t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { Family } from "../schemas/objects/Family.tsx";
import { itsWorkflowsPath, newWorkflowPath, workflowPath } from "./address.ts";
import { useWorkflows } from "./queries.ts";
import { useModuleLock } from "../schemas/objects/ModuleGrid.tsx";

/** In « Modules »: the workflows that one of them has. */
export function ItsWorkflows({ module }: { module: string }) {
  const { tenant, can } = useTenant();
  const { data, error } = useWorkflows();
  const deletable = useModuleLock() === null;
  const workflows = (data ?? [])
    .filter((workflow) => workflow.module === module)
    .toSorted((a, b) => named(a.labels).localeCompare(named(b.labels), culture));
  return (
    <Family
      id="workflows"
      title={t.workflows.title}
      intro={t.workflows.intro}
      error={error}
      items={data && workflows.map(({ id, labels }) => ({ key: id, label: named(labels), to: workflowPath(id), deletable }))}
      all={{ label: t.workflows.seeAll, to: itsWorkflowsPath(module) }}
      add={
        can("schemas.create_modules") &&
        !tenant.settings_locked && { label: t.workflows.create, to: newWorkflowPath(module) }
      }
    />
  );
}
