import { NavLink } from "react-router";
import type { Structure } from "../../../api/types/Structure.ts";
import { useTenant } from "../../../core/tenant.ts";
import { culture, t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import { ErrorNote } from "../../../ui/controls.tsx";
import { Icon } from "../../../ui/Icon.tsx";
import { useWidgets } from "../arrange/queries.ts";
import { blockOf } from "../blocks.ts";
import { MODULE, widgetPath, WIDGETS_PATH } from "../roundTrip.ts";

/** In « Modules »: the widgets that show the objects of one of them. */
export function ItsWidgets({ structure, module }: { structure: Structure; module: string }) {
  const { tenant, path, can } = useTenant();
  const { data, error } = useWidgets();
  const widgets = (data ?? [])
    .filter(({ object }) => blockOf(structure, object) === module)
    .toSorted((a, b) => named(a.labels).localeCompare(named(b.labels), culture));
  // A widget needs an object to show.
  const has = structure.tables.some(({ kind, block }) => kind === "object" && block === module);
  const ofProgram = structure.blocks.some(({ key }) => key === module);
  const may = can(ofProgram ? "schemas.write" : "schemas.create_modules");
  const creates = has && may && !tenant.settings_locked;
  return (
    <nav aria-label={t.building.itsWidgets} className="objects-lists">
      <h2>{t.building.itsWidgets}</h2>
      <ErrorNote error={error} />
      {data && widgets.length === 0 && (
        <p className="muted">
          {t.building.none} {creates && t.building.noneHelp}
        </p>
      )}
      <ul>
        {widgets.map(({ id, labels }) => (
          <li key={id}>
            <NavLink to={path(widgetPath(id))}>{named(labels)}</NavLink>
          </li>
        ))}
        {creates && (
          <li key="+">
            <NavLink
              className="objects-add"
              to={path(`${WIDGETS_PATH}/nouveau?${new URLSearchParams({ [MODULE]: module })}`)}
            >
              <Icon name="plus" size={16} /> {t.building.create}
            </NavLink>
          </li>
        )}
      </ul>
    </nav>
  );
}
