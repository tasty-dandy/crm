import { type ComponentType, lazy, Suspense } from "react";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import type { ObjectLook, ScreenModule } from "../../core/module.ts";
import { t } from "../../i18n/index.ts";
import { named, ownName } from "../../i18n/names.ts";
import { LoadFailure, Loading } from "../../ui/controls.tsx";
import { objectsOf } from "../schemas/objects/model.ts";
import { useStructure } from "../schemas/objects/queries.ts";
import { useOwnModules } from "../schemas/queries.ts";
import { eventPath, eventsPath } from "./address.ts";
import { dateComing } from "./coming.ts";
import { useApplicationEvents } from "./queries.ts";

/** They only come when someone looks at the events. */
const load = () => import("./EventPage.tsx");
/** The program may have changed since this page was opened. */
const failed = (error: unknown) => ({
  default: () => <LoadFailure error={error} retry={() => location.reload()} />,
});
const List = lazy(() =>
  import("./EventsPage.tsx").then((page) => ({ default: page.EventList }), failed),
);
const New = lazy(() => load().then((page) => ({ default: page.NewEvent }), failed));
const Edit = lazy(() => load().then((page) => ({ default: page.EditEvent }), failed));

const OneDate = lazy(() =>
  import("./DateRules.tsx").then((page) => ({ default: page.OneDateRule }), failed),
);

const shown = (Page: ComponentType) => (
  <Suspense fallback={<Loading />}>
    <Page />
  </Suspense>
);

const business_event: ObjectLook = {
  icon: "bolt",
  color: "orange",
  path: (id) => eventPath(id),
};

/** A date of the records that has an event leave. */
const date_rule: ObjectLook = {
  icon: "bolt",
  color: "orange",
  path: (id) => `${eventsPath}/date/${id}`,
};

/** What can happen in the application: the events that each company makes in its modules. */
export const events: ScreenModule = {
  // Under « Modules ».
  menu: () => [],
  routes: [
    { path: eventsPath, element: shown(List) },
    { path: `${eventsPath}/nouveau`, element: shown(New) },
    { path: `${eventsPath}/date/:id`, element: shown(OneDate) },
    { path: `${eventsPath}/*`, element: shown(Edit) },
  ],
  // One that was sent is an « event », when it is about no record.
  objects: { business_event, date_rule, event: { icon: "bolt", color: "orange" } },
  coming: { date_rule: dateComing },
  useObjects: () => {
    const modules = useOwnModules().data;
    const structure = useStructure().data;
    const own = useApplicationEvents().data?.own;
    const moduleName = (field: string, value: JsonValue) => {
      const module = field === "module" && modules?.find(({ key }) => key === value);
      return module ? named(module.labels) : undefined;
    };
    return {
      business_event: { ...business_event, value: moduleName },
      date_rule: {
        ...date_rule,
        value: (field, value) => {
          const { units, sides, past } = t.dates;
          switch (field) {
            case "event": {
              const event = own?.find(({ key }) => key === value);
              return event && named(event.labels);
            }
            case "object":
            case "timezone_of": {
              const object = structure && objectsOf(structure).find((one) => one.object === value);
              return object && ownName(object.one);
            }
            case "unit":
              return units[value as keyof typeof units];
            case "side":
              return sides[value as keyof typeof sides];
            case "when_past":
              return past[value as keyof typeof past];
            case "values":
              return Object.keys(value ?? {}).join(", ");
            default:
              return moduleName(field, value);
          }
        },
      },
    };
  },
};
