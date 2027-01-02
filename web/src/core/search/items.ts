import type { FoundRecord } from "../../api/types/FoundRecord.ts";
import type { OpenedRecord } from "../../api/types/OpenedRecord.ts";
import { t } from "../../i18n/index.ts";
import type { IconName } from "../../ui/Icon.tsx";
import type { Color } from "../../ui/tiles.tsx";
import { lookOf } from "../events.ts";
import type { ScreenModule } from "../module.ts";
import { type Screen, whereIs } from "./places.ts";

/** A line of the list. */
export interface Item {
  key: string;
  name: string;
  /** « Contact », or « Écran ». */
  type: string;
  icon: IconName;
  color: Color;
  /** From the address of the tenant. */
  to: string | undefined;
  /** Where the words are, when they are not in the name. */
  spots: FoundRecord["spots"];
  screen?: Screen;
  record?: { object: string; id: string };
}

export const ofScreen = (screen: Screen): Item => ({
  key: `screen ${screen.path} ${screen.label}`,
  name: screen.label,
  type: t.search.screen,
  icon: screen.icon,
  color: screen.color,
  to: screen.path,
  spots: screen.inside ? [{ label: "", kind: "text", text: whereIs(screen) }] : [],
  screen,
});

export function ofRecord(
  record: Pick<FoundRecord, "object" | "of_type" | "id" | "name"> &
    Partial<Pick<FoundRecord, "spots"> & Pick<OpenedRecord, "opened_at">>,
  modules: ScreenModule[],
): Item {
  const { object, id } = record;
  const { icon, color, path } = lookOf(object, modules);
  return {
    key: `${object} ${id}`,
    name: record.name,
    type: record.of_type,
    icon,
    color,
    to: path?.(id),
    spots: record.spots ?? [],
    record: { object, id },
  };
}
