import { type ComponentType, lazy, Suspense } from "react";
import { Navigate } from "react-router";
import type { FormPlace } from "../../api/types/FormPlace.ts";
import type { FormRight } from "../../api/types/FormRight.ts";
import type { Section } from "../../api/types/Section.ts";
import type { WidgetDefinition } from "../../api/types/WidgetDefinition.ts";
import type { ObjectLook, ScreenModule } from "../../core/module.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { LoadFailure, Loading } from "../../ui/controls.tsx";
import { arrangePath } from "./address.ts";
import { useNames } from "./arrange/queries.ts";
import { useOwnModules } from "../schemas/queries.ts";
import { FORMS_PATH, formPath } from "./forms/address.ts";
import { WIDGETS_PATH, widgetPath } from "./roundTrip.ts";
import { tellLayout, tellWidget, widgetIn, withArriving } from "./telling.ts";

/** They only come when someone arranges a screen or builds a widget. */
const loadArrange = () => import("./arrange/ArrangePage.tsx");
const loadBuild = () => import("./build/WidgetsPage.tsx");
/** The program may have changed since this page was opened. */
const failed = (error: unknown) => ({
  default: () => <LoadFailure error={error} retry={() => location.reload()} />,
});
const Arrange = lazy(() => loadArrange().then((page) => ({ default: page.ArrangePage }), failed));
const New = lazy(() => loadBuild().then((page) => ({ default: page.NewWidget }), failed));
const loadForms = () => import("./forms/FormPage.tsx");
const NewForm = lazy(() => loadForms().then((page) => ({ default: page.NewForm }), failed));
const EditForm = lazy(() => loadForms().then((page) => ({ default: page.EditForm }), failed));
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
const form: ObjectLook = { icon: "box", color: "purple", path: (id) => formPath(id) };
const layout: ObjectLook = {
  icon: "sliders",
  color: "purple",
  at: ({ screen }) => screen && arrangePath(screen, null),
};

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
    { path: FORMS_PATH, element: <ToModules /> },
    { path: `${FORMS_PATH}/nouvelle`, element: shown(NewForm) },
    { path: `${FORMS_PATH}/:id`, element: shown(EditForm) },
  ],
  objects: { widget, form, screen_layout: layout },
  useObjects: (changes) => {
    const names = withArriving(useNames(), changes);
    const modules = useOwnModules().data ?? [];
    const nameOf = (list: { key: string; label: string }[], value: unknown) =>
      list.find(({ key }) => key === value)?.label;
    const screenName = (key: unknown) =>
      nameOf(names.screens.map((one) => ({ key: one.key, label: named(one.names) })), key);
    return {
      widget: {
        ...widget,
        value: (field, value, whole) => {
          if (field === "definition") {
            const known = widgetIn(whole, value, names);
            return tellWidget(value as unknown as WidgetDefinition, names, known);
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
      form: {
        ...form,
        value: (field, value) => {
          if (field === "module") {
            return nameOf(modules.map(({ key, labels }) => ({ key, label: named(labels) })), value);
          }
          // Enough to tell two codes apart.
          if (field === "fingerprint") return String(value).slice(0, 12);
          if (field === "places") {
            const places = value as unknown as FormPlace[];
            return places
              .map(({ labels, type }) => `${named(labels)} (${t.forms.types[type]})`)
              .join(", ");
          }
          if (field === "rights") {
            return (value as FormRight[]).map((right) => t.forms.rightNames[right]).join(", ");
          }
          return undefined;
        },
      },
      screen_layout: {
        ...layout,
        title: screenName,
        value: (field, value) => {
          if (field === "definition") {
            return tellLayout(value as unknown as Section[], names);
          }
          if (field === "screen") {
            return screenName(value);
          }
          return undefined;
        },
      },
    };
  },
};
