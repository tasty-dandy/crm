import type { GuardGroup } from "../../api/types/GuardGroup.ts";
import type { ScreenModule } from "../../core/module.ts";
import { t } from "../../i18n/index.ts";
import { sentence } from "./definition.ts";
import { GuardList } from "./GuardList.tsx";
import { EditGuard, NewGuard } from "./GuardPage.tsx";

/** Conditions with a name, that the settings of all the blocks can use. */
export const guards: ScreenModule = {
  menu: () => [{ path: "guards", label: t.guards.title, icon: "check", color: "teal" }],
  routes: [
    { path: "guards", element: <GuardList /> },
    { path: "guards/nouveau", element: <NewGuard /> },
    { path: "guards/:id", element: <EditGuard /> },
  ],
  objects: {
    guard: {
      icon: "check",
      color: "teal",
      path: (id) => `guards/${id}`,
      value: (field, value) =>
        field === "definition"
          ? // The journal knows no name: the keys are shown.
            sentence({ types: [], lists: [] }, "", value as unknown as GuardGroup)
          : undefined,
    },
  },
};
