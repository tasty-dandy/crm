import { lazy, Suspense } from "react";
import type { Section } from "../../api/types/Section.ts";
import type { WidgetDefinition } from "../../api/types/WidgetDefinition.ts";
import type { ObjectLook, ScreenModule } from "../../core/module.ts";
import { named } from "../../i18n/names.ts";
import { LoadFailure, Loading } from "../../ui/controls.tsx";
import { useNames } from "./arrange/queries.ts";
import { tellLayout, tellWidget } from "./telling.ts";

/** Only comes when someone arranges a screen. The program may have changed since. */
const Arrange = lazy(() =>
  import("./arrange/ArrangePage.tsx").then(
    ({ ArrangePage }) => ({ default: ArrangePage }),
    (error: unknown) => ({
      default: () => <LoadFailure error={error} retry={() => location.reload()} />,
    }),
  ),
);

const widget: ObjectLook = { icon: "box", color: "purple" };
const layout: ObjectLook = { icon: "sliders", color: "purple" };

/** What each company puts on its screens. */
export const widgets: ScreenModule = {
  // From the screens themselves.
  menu: () => [],
  routes: [
    {
      path: "personnaliser/:screen/:record?",
      element: (
        <Suspense fallback={<Loading />}>
          <Arrange />
        </Suspense>
      ),
    },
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
