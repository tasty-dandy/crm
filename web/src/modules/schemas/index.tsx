import type { FieldType } from "../../api/types/FieldType.ts";
import type { ScreenModule } from "../../core/module.ts";
import { GroupPage } from "./GroupPage.tsx";
import { Properties } from "./Properties.tsx";
import { t } from "../../i18n/index.ts";

/** Custom properties. The other blocks show theirs with these components. */
export const schemas: ScreenModule = {
  menu: () => [
    { path: "proprietes", label: t.schemas.properties, icon: "sliders", color: "purple" },
  ],
  objects: {
    schema: {
      icon: "sliders",
      color: "purple",
      path: () => "proprietes",
      value: (field, value) =>
        field === "type" ? t.schemas.types[value as FieldType] : undefined,
    },
  },
  routes: [
    { path: "proprietes", element: <Properties /> },
    { path: "proprietes/groupes/:id", element: <GroupPage /> },
  ],
};
