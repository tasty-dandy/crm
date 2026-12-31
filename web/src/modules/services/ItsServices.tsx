import { NavLink } from "react-router";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { ErrorNote } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { useOwnModules } from "../schemas/queries.ts";
import { newServicePath, servicePath } from "./address.ts";
import { offersOf } from "./offers.ts";
import { fullName, useOffers, useServices } from "./queries.ts";
import "./services.css";

/** In « Modules »: the services that one of them can call, and who proposes each. */
export function ItsServices({ module }: { module: string }) {
  const { path, can } = useTenant();
  const reads = can("schemas.write");
  const { data, error } = useOffers(module, reads);
  const services = useServices(reads);
  const modules = useOwnModules().data ?? [];
  if (!reads) return null;
  const known = data && services.data ? data : [];
  const by = (key: string | null) => {
    if (key === null) return t.services.byCrm;
    const labels = modules.find((one) => one.key === key)?.labels;
    return t.services.byModule(labels ? named(labels) : key);
  };
  return (
    <nav aria-label={t.services.title} className="objects-lists">
      <h2>{t.services.title}</h2>
      <ErrorNote error={error ?? services.error} />
      <ul className="service-offers">
        {offersOf(known, module).map((offer) => {
          const described = services.data?.find((one) => fullName(one) === offer.name);
          const told = (
            <>
              {named(offer.labels)}
              <small className="muted">{by(offer.module)}</small>
            </>
          );
          return (
            <li key={offer.name}>
              {described ? (
                <NavLink to={path(servicePath(described.id))}>{told}</NavLink>
              ) : (
                // The CRM's own: there is nothing to set.
                <span>{told}</span>
              )}
            </li>
          );
        })}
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
