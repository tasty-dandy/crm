import { type ComponentType, lazy, Suspense } from "react";
import { Navigate } from "react-router";
import type { Section } from "../../api/types/Section.ts";
import type { WidgetDefinition } from "../../api/types/WidgetDefinition.ts";
import type { ObjectLook, ScreenModule } from "../../core/module.ts";
import { useTenant } from "../../core/tenant.ts";
import { named } from "../../i18n/names.ts";
import { LoadFailure, Loading } from "../../ui/controls.tsx";
import { useNames } from "./arrange/queries.ts";
import { WIDGETS_PATH, widgetPath } from "./roundTrip.ts";
import { tellLayout, tellWidget } from "./telling.ts";

/** They only come when someone arranges a screen or builds a widget. */
const loadArrange = () => import("./arrange/ArrangePage.tsx");
const loadBuild = () => import("./build/WidgetsPage.tsx");
/** The program may have changed since this page was opened. */
const failed = (error: unknown) => ({
  default: () => <LoadFailure error={error} retry={() => location.reload()} />,
});
const Arrange = lazy(() => loadArrange().then((page) => ({ default: page.ArrangePage }), failed));
const New = lazy(() => loadBuild().then((page) => ({ default: page.NewWidget }), failed));
const Edit = lazy(() => loadBuild().then((page) => ({ default: page.EditWidget }), failed));

const shown = (Page: ComponentType) => (
  <Suspense fallback={<Loading />}>
    <Page />
  </Suspense>
);

/** Its widgets are listed beside the objects of each module. */
function ToModules() {
  const { path } = useTenant();
  return <Navigate to={path("objets")} replace />;
}

const widget: ObjectLook = { icon: "box", color: "purple", path: (id) => widgetPath(id) };
const layout: ObjectLook = { icon: "sliders", color: "purple" };

/** What each company puts on its screens. */
export const widgets: ScreenModule = {
  // From the screens themselves.
  menu: () => [],
  routes: [
    {
      path: "personnaliser/:screen/:record?",
      element: shown(Arrange),
    },
    // Under « Modules ».
    { path: WIDGETS_PATH, element: <ToModules /> },
    { path: `${WIDGETS_PATH}/nouveau`, element: shown(New) },
    { path: `${WIDGETS_PATH}/:id`, element: shown(Edit) },
  ],
  objects: { widget, screen_layout: layout },
  useObjects: () => {
    const names = useNames();
    const nameOf = (list: { key: string; label: string }[], value: unknown) =>
      list.find(({ key }) => key === value)?.label;
    return {
      widget: {
        ...widget,
        value: (field, value) => {
          if (field === "definition") {
            return tellWidget(value as unknown as WidgetDefinition, names);
          }
          if (field === "component") {
            const known = names.components.map((one) => ({ key: one.key, label: named(one.names) }));
            return nameOf(known, value);
          }
          if (field === "object") {
            const known = names.objects.map((one) => ({ key: one.object, label: named(one.one) }));
            return nameOf(known, value);
          }
          return undefined;
        },
      },
      screen_layout: {
        ...layout,
        value: (field, value) => {
          if (field === "definition") {
            return tellLayout(value as unknown as Section[], names);
          }
          if (field === "screen") {
            const known = names.screens.map((one) => ({ key: one.key, label: named(one.names) }));
            return nameOf(known, value);
          }
          return undefined;
        },
      },
    };
  },
};
