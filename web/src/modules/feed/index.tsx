import type { ObjectLook, ScreenModule } from "../../core/module.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { FEED_PAGE, VIEWS_PAGE } from "./exposure.ts";
import { useExposure } from "./queries.ts";

const look: ObjectLook = { icon: "table", color: "teal", path: () => FEED_PAGE };

const viewLook: ObjectLook = { ...look, path: (id) => `${VIEWS_PAGE}/${id}` };

/** The CRM as a source for the programs that make reports. Its page is in the settings. */
export const feed: ScreenModule = {
  menu: () => [],
  routes: [],
  objects: { data_exposure: look, report_view: viewLook, snowflake: look },
  useObjects: () => {
    const { tenant } = useTenant();
    const objects = useExposure(tenant.is_admin).data?.objects ?? [];
    const title = (key: string) => {
      const object = objects.find((one) => one.object === key);
      return object && named(object.labels);
    };
    const names = new Map(
      objects.flatMap(({ columns }) => columns.map(({ key, labels }) => [key, named(labels)])),
    );
    return {
      report_view: {
        ...viewLook,
        value: (field, value) =>
          field === "object" && typeof value === "string" ? title(value) : undefined,
      },
      data_exposure: {
        ...look,
        title,
        value: (field, value) => {
          if (field === "object") return typeof value === "string" ? title(value) : undefined;
          if (!Array.isArray(value)) return undefined;
          // One that is not there any more keeps its technical name.
          const told = value.map((key) => names.get(String(key)) ?? String(key));
          return told.length > 0 ? told.join(", ") : t.feed.noColumn;
        },
      },
    };
  },
};
