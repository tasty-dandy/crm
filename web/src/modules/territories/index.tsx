import { type ComponentType, lazy, Suspense } from "react";
import type { ObjectLook, ScreenModule } from "../../core/module.ts";
import { t } from "../../i18n/index.ts";
import { Loading } from "../../ui/controls.tsx";
import { missingScreen } from "../../ui/outdated.tsx";
import { draftPath, TERRITORY_PATH, zoneSetPath } from "./address.ts";

const Territory = lazy(() =>
  import("./TerritoryPage.tsx").then((page) => ({ default: page.TerritoryPage }), missingScreen),
);
const File = lazy(() =>
  import("./ZoneFilePage.tsx").then((page) => ({ default: page.ZoneFilePage }), missingScreen),
);
const Zones = lazy(() =>
  import("./ZoneSetPage.tsx").then((page) => ({ default: page.ZoneSetPage }), missingScreen),
);

const shown = (Page: ComponentType) => (
  <Suspense fallback={<Loading />}>
    <Page />
  </Suspense>
);

/** The cells are in the settings of the company, as its currencies. */
const grid: ObjectLook = { icon: "pin", color: "teal", path: () => "reglages" };
const zones: ObjectLook = { icon: "pin", color: "teal", path: zoneSetPath };

/** The territory of the company, cut in cells. */
export const territories: ScreenModule = {
  menu: () => [
    {
      path: TERRITORY_PATH,
      label: t.territories.title,
      icon: zones.icon,
      color: zones.color,
      // Only administrators have it.
      permission: "admin",
    },
  ],
  routes: [
    { path: TERRITORY_PATH, element: shown(Territory) },
    { path: draftPath(":id"), element: shown(File) },
    { path: zoneSetPath(":id"), element: shown(Zones) },
  ],
  objects: { territory_grid: grid, zone_set: zones },
};
