import { lazy, Suspense } from "react";
import type { ObjectLook, ScreenModule } from "../../core/module.ts";
import { t } from "../../i18n/index.ts";
import { named, ownName } from "../../i18n/names.ts";
import { Loading } from "../../ui/controls.tsx";
import { missingScreen } from "../../ui/outdated.tsx";
import { useGuards } from "../guards/queries.ts";
import { useOwnModules } from "../schemas/queries.ts";
import { itsTypesPath, RELATIONS_PATH } from "./address.ts";
import { useObjects } from "./queries.ts";

/** It only comes when someone sets the types. */
const List = lazy(() =>
  import("./TypesPage.tsx").then((page) => ({ default: page.RelationTypeList }), missingScreen),
);

const type: ObjectLook = {
  icon: "link",
  color: "teal",
  at: ({ module }) => (module ? itsTypesPath(module) : undefined),
};
const relation: ObjectLook = { icon: "link", color: "blue" };

const OBJECTS = ["source", "target", "middle", "source_object", "target_object", "middle_object"];
const GUARDS = ["guard", "offer_guard", "search_guard"];

/** What relates two records of any objects, as each company decides. */
export const relations: ScreenModule = {
  // Under « Modules », and on the pages of the records.
  menu: () => [],
  routes: [
    {
      path: RELATIONS_PATH,
      element: (
        <Suspense fallback={<Loading />}>
          <List />
        </Suspense>
      ),
    },
  ],
  objects: { relation_type: type, relation },
  useObjects: () => {
    const objects = useObjects();
    const modules = useOwnModules().data;
    const guards = useGuards().data;
    const value: ObjectLook["value"] = (field, value) => {
      if (typeof value !== "string") return undefined;
      if (OBJECTS.includes(field)) {
        const names = objects(value)?.names;
        return names && ownName(names);
      }
      if (GUARDS.includes(field)) {
        const guard = guards?.find(({ key }) => key === value);
        return guard && named(guard.labels);
      }
      if (field === "module") {
        const module = modules?.find(({ key }) => key === value);
        return module && named(module.labels);
      }
      if (field !== "sources" && field !== "targets") return undefined;
      return value === "one" ? t.relations.one : t.relations.many;
    };
    return { relation_type: { ...type, value }, relation: { ...relation, value } };
  },
};
