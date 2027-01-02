import type { Structure } from "../../../api/types/Structure.ts";
import { useTenant } from "../../../core/tenant.ts";
import { culture, t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import { Family } from "../../schemas/objects/Family.tsx";
import { useWidgets } from "../arrange/queries.ts";
import { blockOf } from "../blocks.ts";
import { MODULE, widgetPath, WIDGETS_PATH } from "../roundTrip.ts";

/** In « Modules »: the widgets that show the objects of one of them. */
export function ItsWidgets({ structure, module }: { structure: Structure; module: string }) {
  const { tenant, can } = useTenant();
  const { data, error } = useWidgets();
  const widgets = (data ?? [])
    .filter(({ object }) => blockOf(structure, object) === module)
    .toSorted((a, b) => named(a.labels).localeCompare(named(b.labels), culture));
  // A widget needs an object to show.
  const has = structure.tables.some(({ kind, block }) => kind === "object" && block === module);
  const ofProgram = structure.blocks.some(({ key }) => key === module);
  const may = can(ofProgram ? "schemas.write" : "schemas.create_modules");
  const deletable = may && !tenant.settings_locked;
  const creates = has && deletable;
  return (
    <Family
      id="widgets"
      title={t.building.title}
      intro={t.building.intro}
      error={error}
      items={data && widgets.map(({ id, labels }) => ({ key: id, label: named(labels), to: widgetPath(id), deletable }))}
      add={
        creates && {
          label: t.building.create,
          to: `${WIDGETS_PATH}/nouveau?${new URLSearchParams({ [MODULE]: module })}`,
        }
      }
    />
  );
}
