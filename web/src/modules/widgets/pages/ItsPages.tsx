import { NavLink } from "react-router";
import { useTenant } from "../../../core/tenant.ts";
import { culture, t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import { ErrorNote } from "../../../ui/controls.tsx";
import { Icon } from "../../../ui/Icon.tsx";
import { pathToNewPage, pathToPage } from "../address.ts";
import { useOwnPages } from "../arrange/queries.ts";

/** In « Modules »: the pages of a module that the tenant made. */
export function ItsPages({ module }: { module: string }) {
  const { tenant, path, can } = useTenant();
  const { data, error } = useOwnPages();
  const pages = (data ?? [])
    .filter((page) => page.module === module)
    .toSorted((a, b) => named(a.labels).localeCompare(named(b.labels), culture));
  const creates = can("schemas.create_modules") && !tenant.settings_locked;
  return (
    <nav aria-label={t.pages.itsPages} className="objects-lists">
      <h2>{t.pages.itsPages}</h2>
      <ErrorNote error={error} />
      {data && pages.length === 0 && <p className="muted">{t.pages.none}</p>}
      <ul>
        {pages.map(({ id, key, labels }) => (
          <li key={id}>
            <NavLink to={path(pathToPage(module, key))}>{named(labels)}</NavLink>
          </li>
        ))}
        {creates && (
          <li key="+">
            <NavLink className="objects-add" to={path(pathToNewPage(module))}>
              <Icon name="plus" size={16} /> {t.pages.add}
            </NavLink>
          </li>
        )}
      </ul>
    </nav>
  );
}
