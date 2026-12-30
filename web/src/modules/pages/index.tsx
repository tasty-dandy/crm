import { type ComponentType, lazy, Suspense, useMemo } from "react";
import type { OwnPage } from "../../api/types/OwnPage.ts";
import type { ObjectLook, ScreenModule } from "../../core/module.ts";
import { named, ownName } from "../../i18n/names.ts";
import { LoadFailure, Loading } from "../../ui/controls.tsx";
import { objectsOf } from "../schemas/objects/model.ts";
import { useStructure } from "../schemas/objects/queries.ts";
import { pageAt, pathToPage } from "../widgets/address.ts";
import { useOwnPages } from "../widgets/arrange/queries.ts";
import { SeenPage } from "../widgets/pages/SeenPage.tsx";

/** They only come when someone composes a page. */
const load = () => import("../widgets/pages/PagesPage.tsx");
/** The program may have changed since this page was opened. */
const failed = (error: unknown) => ({
  default: () => <LoadFailure error={error} retry={() => location.reload()} />,
});
const Compose = lazy(() => load().then((page) => ({ default: page.ComposePage }), failed));
const New = lazy(() => load().then((page) => ({ default: page.NewPage }), failed));

const shown = (Page: ComponentType) => (
  <Suspense fallback={<Loading />}>
    <Page />
  </Suspense>
);

const NONE: OwnPage[] = [];
const look = (pages: OwnPage[]): ObjectLook => ({
  icon: "page",
  color: "purple",
  path: (id) => {
    const page = pages.find((one) => one.id === id);
    return page ? pathToPage(page.module, page.key) : "objets";
  },
});

/** The pages that the tenant made in its modules. */
export const pages: ScreenModule = {
  // Only known once the tenant is.
  menu: () => [],
  useTenantPart: () => {
    const { data = NONE, isPending } = useOwnPages();
    return useMemo(
      () => ({
        waiting: isPending,
        menu: () =>
          data.map(({ module, key, labels, screen, read, follows, in_menu }) => ({
            path: pageAt(module, key),
            label: named(labels),
            icon: "page",
            color: "purple",
            permission: read,
            name: screen,
            ...(follows && { follows }),
            hidden: !in_menu,
          })),
        objects: { page: look(data) },
      }),
      [data, isPending],
    );
  },
  useObjects: () => {
    const { data = NONE } = useOwnPages();
    const structure = useStructure().data;
    const nameOf = (key: unknown) => {
      const page = data.find(({ screen }) => screen === key);
      if (page) return named(page.labels);
      const table = structure && objectsOf(structure).find(({ object }) => object === key);
      return table && ownName(table.names);
    };
    return {
      page: { ...look(data), value: (field, value) => (field === "follows" ? nameOf(value) : undefined) },
    };
  },
  routes: [
    { path: "pages/:module/:page", element: <SeenPage /> },
    // Under « Modules ».
    { path: "objets/nos-modules/:module/nouvelle-page", element: shown(New) },
    { path: "objets/nos-modules/:module/pages/:page", element: shown(Compose) },
  ],
};
