import { NavLink } from "react-router";
import { useTenant } from "../../core/tenant.ts";
import { culture, t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { ErrorNote } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { eventPath, eventsPath, newEventPath } from "./address.ts";
import { useApplicationEvents } from "./queries.ts";

/** In « Modules »: the events that one of them brings to the whole application. */
export function ItsEvents({ module }: { module: string }) {
  const { tenant, path, can } = useTenant();
  const { data, error } = useApplicationEvents();
  const events = (data?.own ?? [])
    .filter((event) => event.module === module)
    .toSorted((a, b) => named(a.labels).localeCompare(named(b.labels), culture));
  return (
    <nav aria-label={t.events.itsEvents} className="objects-lists">
      <h2>{t.events.itsEvents}</h2>
      <ErrorNote error={error} />
      {data && events.length === 0 && <p className="muted">{t.events.noneHere}</p>}
      <ul>
        {events.map(({ id, labels }) => (
          <li key={id}>
            <NavLink to={path(eventPath(id))}>{named(labels)}</NavLink>
          </li>
        ))}
        <li key="*">
          <NavLink end to={path(eventsPath)}>
            {t.events.seeAll}
          </NavLink>
        </li>
        {can("schemas.create_modules") && !tenant.settings_locked && (
          <li key="+">
            <NavLink className="objects-add" to={path(newEventPath(module))}>
              <Icon name="plus" size={16} /> {t.events.create}
            </NavLink>
          </li>
        )}
      </ul>
    </nav>
  );
}
