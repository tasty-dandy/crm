import { type ComponentType, lazy, Suspense } from "react";
import type { GuardGroup } from "../../api/types/GuardGroup.ts";
import type { ObjectLook, ScreenModule } from "../../core/module.ts";
import { Loading } from "../../ui/controls.tsx";
import { missingScreen } from "../../ui/outdated.tsx";
import { anyOf, NOTHING_KNOWN, sentence } from "./definition.ts";
import { useKnown } from "./queries.ts";

/** They are a part of the screen of the objects, which only comes when it is shown. */
const load = () => import("./GuardsPage.tsx");
const List = lazy(() => load().then((page) => ({ default: page.GuardList }), missingScreen));
const New = lazy(() => load().then((page) => ({ default: page.NewGuard }), missingScreen));
const Edit = lazy(() => load().then((page) => ({ default: page.EditGuard }), missingScreen));

const shown = (Page: ComponentType) => (
  <Suspense fallback={<Loading />}>
    <Page />
  </Suspense>
);

const look: ObjectLook = {
  icon: "check",
  color: "teal",
  path: (id) => `objets/guards/${id}`,
};

/** Conditions with a name, that the settings of all the blocks can use. */
export const guards: ScreenModule = {
  // Under « Modules ».
  menu: () => [],
  routes: [
    { path: "objets/guards", element: shown(List) },
    { path: "objets/guards/nouveau", element: shown(New) },
    { path: "objets/guards/:id", element: shown(Edit) },
  ],
  objects: { guard: look },
  useObjects: () => {
    const known = useKnown().data ?? NOTHING_KNOWN;
    return {
      guard: {
        ...look,
        value: (field, value) =>
          field === "definition"
            ? sentence(known, anyOf(known), value as unknown as GuardGroup)
            : undefined,
      },
    };
  },
};
