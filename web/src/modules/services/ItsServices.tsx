import { NavLink } from "react-router";
import { useTenant } from "../../core/tenant.ts";
import { culture, t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { ErrorNote } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { newServicePath, servicePath } from "./address.ts";
import { useServices } from "./queries.ts";

/** In « Modules »: the outside services that one of them describes. */
export function ItsServices({ module }: { module: string }) {
  const { path, can } = useTenant();
  const reads = can("schemas.write");
  const { data, error } = useServices(reads);
  if (!reads) return null;
  const services = (data ?? [])
    .filter((service) => service.module === module)
    .toSorted((a, b) => named(a.labels).localeCompare(named(b.labels), culture));
  return (
    <nav aria-label={t.services.itsServices} className="objects-lists">
      <h2>{t.services.itsServices}</h2>
      <ErrorNote error={error} />
      {data && services.length === 0 && <p className="muted">{t.services.none}</p>}
      <ul>
        {services.map(({ id, labels }) => (
          <li key={id}>
            <NavLink to={path(servicePath(id))}>{named(labels)}</NavLink>
          </li>
        ))}
        {can("schemas.create_modules") && (
          <li key="+">
            <NavLink className="objects-add" to={path(newServicePath(module))}>
              <Icon name="plus" size={16} /> {t.services.create}
            </NavLink>
          </li>
        )}
      </ul>
    </nav>
  );
}
