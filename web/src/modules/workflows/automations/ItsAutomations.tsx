import { useTenant } from "../../../core/tenant.ts";
import { culture, t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import { Family } from "../../schemas/objects/Family.tsx";
import { automationPath, itsAutomationsPath, newAutomationPath } from "./address.ts";
import { useAutomations } from "./queries.ts";
import { useModuleLock } from "../../schemas/objects/ModuleGrid.tsx";

/** In « Modules »: the automations that one of them has. */
export function ItsAutomations({ module }: { module: string }) {
  const { tenant, can } = useTenant();
  const { data, error } = useAutomations();
  const deletable = useModuleLock() === null;
  const automations = (data ?? [])
    .filter((one) => one.module === module)
    .toSorted((a, b) => named(a.labels).localeCompare(named(b.labels), culture));
  return (
    <Family
      id="automations"
      title={t.automations.title}
      intro={t.automations.intro}
      error={error}
      items={
        data &&
        automations.map(({ id, labels }) => ({ key: id, label: named(labels), to: automationPath(id), deletable }))
      }
      all={{ label: t.automations.seeAll, to: itsAutomationsPath(module) }}
      add={
        can("schemas.create_modules") &&
        !tenant.settings_locked && { label: t.automations.create, to: newAutomationPath(module) }
      }
    />
  );
}
