import { NavLink } from "react-router";
import type { Structure } from "../../../api/types/Structure.ts";
import { useTenant } from "../../../core/tenant.ts";
import { culture, t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import { ErrorNote } from "../../../ui/controls.tsx";
import { Icon } from "../../../ui/Icon.tsx";
import { newModulePath } from "../../schemas/objects/place.ts";
import { arrangePath, pathToNewPage, pathToPage } from "../address.ts";
import { useOwnPages, useScreens } from "../arrange/queries.ts";
import { blockOf } from "../blocks.ts";

/** In « Modules »: the pages of one of them. */
export function ItsPages({ structure, module }: { structure: Structure; module: string }) {
  const ofProgram = structure.blocks.some(({ key }) => key === module);
  return ofProgram ? (
    <SuppliedPages structure={structure} module={module} />
  ) : (
    <OwnPages module={module} />
  );
}

/** Those of a module that the tenant made. */
function OwnPages({ module }: { module: string }) {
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
        {pages.map(({ id, key, labels, kind }) => (
          <li key={id}>
            <NavLink to={path(pathToPage(module, key))}>
              {named(labels)}
              {kind !== "widgets" && <small>{t.pages.kinds[kind]}</small>}
            </NavLink>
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

/** Those that the CRM supplies: the pages of its records. Others are made in a module of the tenant. */
function SuppliedPages({ structure, module }: { structure: Structure; module: string }) {
  const { tenant, production, path, can } = useTenant();
  const { data, error } = useScreens();
  // They are only there to be composed.
  if (!can("schemas.write")) return null;
  const pages = (data ?? []).filter(
    ({ object, module: own }) =>
      own === null && object !== null && blockOf(structure, object) === module,
  );
  return (
    <nav aria-label={t.pages.itsPages} className="objects-lists">
      <h2>{t.pages.itsPages}</h2>
      <ErrorNote error={error} />
      <ul>
        {pages.map(({ key, names, layout }) => (
          <li key={key}>
            <NavLink to={path(arrangePath(key, null))}>
              {named(names)}
              <small>{layout === null ? t.arrange.original : t.arrange.arranged}</small>
            </NavLink>
          </li>
        ))}
      </ul>
      {/* A copy is one of the same company. */}
      <p className="muted">{t.pages.madeInModules((production ?? tenant).name)}</p>
      {can("schemas.create_modules") && !tenant.settings_locked && (
        <ul>
          <li>
            <NavLink className="objects-add" to={path(newModulePath)}>
              <Icon name="plus" size={16} /> {t.modules.add}
            </NavLink>
          </li>
        </ul>
      )}
    </nav>
  );
}
