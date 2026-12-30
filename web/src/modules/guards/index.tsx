import { type ComponentType, lazy, Suspense } from "react";
import type { GuardGroup } from "../../api/types/GuardGroup.ts";
import type { ObjectLook, ScreenModule } from "../../core/module.ts";
import { LoadFailure, Loading } from "../../ui/controls.tsx";
import { anyOf, NOTHING_KNOWN, sentence } from "./definition.ts";
import { useKnown } from "./queries.ts";

/** They are a part of the screen of the objects, which only comes when it is shown. */
const load = () => import("./GuardsPage.tsx");
/** The program may have changed since this page was opened. */
const failed = (error: unknown) => ({
  default: () => <LoadFailure error={error} retry={() => location.reload()} />,
});
const List = lazy(() => load().then((page) => ({ default: page.GuardList }), failed));
const New = lazy(() => load().then((page) => ({ default: page.NewGuard }), failed));
const Edit = lazy(() => load().then((page) => ({ default: page.EditGuard }), failed));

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
