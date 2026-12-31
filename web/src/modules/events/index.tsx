import { type ComponentType, lazy, Suspense } from "react";
import type { ObjectLook, ScreenModule } from "../../core/module.ts";
import { named } from "../../i18n/names.ts";
import { LoadFailure, Loading } from "../../ui/controls.tsx";
import { useOwnModules } from "../schemas/queries.ts";
import { eventPath, eventsPath } from "./address.ts";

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

/** What can happen in the application: the events that each company makes in its modules. */
export const events: ScreenModule = {
  // Under « Modules ».
  menu: () => [],
  routes: [
    { path: eventsPath, element: shown(List) },
    { path: `${eventsPath}/nouveau`, element: shown(New) },
    { path: `${eventsPath}/*`, element: shown(Edit) },
  ],
  // One that was sent is an « event », when it is about no record.
  objects: { business_event, event: { icon: "bolt", color: "orange" } },
  useObjects: () => {
    const modules = useOwnModules().data;
    return {
      business_event: {
        ...business_event,
        value: (field, value) => {
          const module = field === "module" && modules?.find(({ key }) => key === value);
          return module ? named(module.labels) : undefined;
        },
      },
    };
  },
};
