import { type ComponentType, lazy, Suspense } from "react";
import type { FieldType } from "../../api/types/FieldType.ts";
import type { ScreenModule } from "../../core/module.ts";
import { t } from "../../i18n/index.ts";
import { tableName } from "../../i18n/names.ts";
import { LoadFailure, Loading } from "../../ui/controls.tsx";

/** The diagram is heavy: it only comes with the screen that shows it. */
const load = () => import("./objects/ObjectsPage.tsx");
/** The program may have changed since this page was opened. */
const failed = (error: unknown) => ({
  default: () => <LoadFailure error={error} retry={() => location.reload()} />,
});
const Objects = lazy(() => load().then((page) => ({ default: page.ObjectsPage }), failed));
const OldProperties = lazy(() => load().then((page) => ({ default: page.OldProperties }), failed));

const shown = (Page: ComponentType) => (
  <Suspense fallback={<Loading />}>
    <Page />
  </Suspense>
);

/** The objects, and their custom properties: the other blocks show theirs with these components. */
export const schemas: ScreenModule = {
  menu: () => [{ path: "objets", label: t.objects.title, icon: "tree", color: "orange" }],
  objects: {
    schema: {
      icon: "sliders",
      color: "purple",
      path: () => "objets",
      owner: (owner) => {
        const { target, name } = owner as { target: string | null; name: string };
        return target ? tableName(target) : name;
      },
      value: (field, value) =>
        field === "type"
          ? t.schemas.types[value as FieldType]
          : (field === "minimum" || field === "maximum") && value === "today"
            ? t.norms.entryDay
            : undefined,
    },
    list: { icon: "tree", color: "orange", path: () => "objets" },
    layout: {
      icon: "tree",
      color: "orange",
      path: () => "objets",
      value: (field, value) =>
        field === "places" ? t.objects.tables(Object.keys(value as object).length) : undefined,
    },
    module: { icon: "box", color: "orange", path: () => "objets" },
    norm: { icon: "check", color: "orange", path: () => "objets" },
    list_value: { icon: "tree", color: "orange", path: () => "objets" },
  },
  routes: [
    { path: "objets", element: shown(Objects) },
    { path: "objets/:object/*", element: shown(Objects) },
    { path: "proprietes", element: shown(OldProperties) },
    { path: "proprietes/groupes/:id", element: shown(OldProperties) },
  ],
};
