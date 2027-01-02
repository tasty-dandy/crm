import { useTenant } from "../../core/tenant.ts";
import { culture, t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { Family } from "../schemas/objects/Family.tsx";
import { eventPath, eventsPath, newEventPath } from "./address.ts";
import { useApplicationEvents } from "./queries.ts";
import { useModuleLock } from "../schemas/objects/ModuleGrid.tsx";

/** In « Modules »: the events that one of them brings to the whole application. */
export function ItsEvents({
  module,
  own,
}: {
  module: string;
  /** Whether the tenant made this module: the others bring none of these. */
  own: boolean;
}) {
  const { tenant, can } = useTenant();
  const { data, error } = useApplicationEvents();
  const deletable = useModuleLock() === null;
  const events = (data?.own ?? [])
    .filter((event) => event.module === module)
    .toSorted((a, b) => named(a.labels).localeCompare(named(b.labels), culture));
  return (
    <Family
      id="events"
      title={t.events.title}
      intro={t.events.intro}
      error={error}
      items={data && events.map(({ id, labels }) => ({ key: id, label: named(labels), to: eventPath(id), deletable }))}
      // Even without any: the page also has those that the CRM raises.
      all={{ label: t.events.seeAll, to: eventsPath, always: true }}
      add={
        own &&
        can("schemas.create_modules") &&
        !tenant.settings_locked && { label: t.events.create, to: newEventPath(module) }
      }
    />
  );
}
