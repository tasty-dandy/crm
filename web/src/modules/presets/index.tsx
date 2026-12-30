import { type ComponentType, lazy, Suspense } from "react";
import type { Labels } from "../../api/types/Labels.ts";
import type { ObjectLook, ScreenModule } from "../../core/module.ts";
import { t } from "../../i18n/index.ts";
import { named, ownName } from "../../i18n/names.ts";
import { capital } from "../../i18n/words.ts";
import { LoadFailure, Loading } from "../../ui/controls.tsx";
import { isObject } from "../schemas/values.ts";
import { constantsIn, fieldLines, propertyLines } from "./fields.ts";
import { useFillable } from "./queries.ts";

/** They are a part of the screen of the objects, which only comes when it is shown. */
const load = () => import("./PresetsPage.tsx");
/** The program may have changed since this page was opened. */
const failed = (error: unknown) => ({
  default: () => <LoadFailure error={error} retry={() => location.reload()} />,
});
const List = lazy(() => load().then((page) => ({ default: page.PresetList }), failed));
const New = lazy(() => load().then((page) => ({ default: page.NewPreset }), failed));
const Edit = lazy(() => load().then((page) => ({ default: page.EditPreset }), failed));

const shown = (Page: ComponentType) => (
  <Suspense fallback={<Loading />}>
    <Page />
  </Suspense>
);

const look: ObjectLook = {
  icon: "check",
  color: "purple",
  path: (id) => `objets/presets/${id}`,
  owner: (owner) =>
    isObject(owner) && isObject(owner.labels)
      ? t.presets.one + t.common.colon + named(owner.labels as Labels)
      : "",
};

/** Values to start with, that the profiles give to people. */
export const presets: ScreenModule = {
  // Under « Objets ».
  menu: () => [],
  routes: [
    { path: "objets/presets", element: shown(List) },
    { path: "objets/presets/nouveau", element: shown(New) },
    { path: "objets/presets/:id", element: shown(Edit) },
  ],
  objects: { preset: look },
  useObjects: () => {
    const known = useFillable().data;
    return {
      preset: {
        ...look,
        value: (field, value) => {
          if (!known) return undefined;
          if (field === "target") {
            const object = known.objects.find(({ target }) => target === value);
            return object && capital(ownName(object.one));
          }
          if (!isObject(value) || !["fields", "extended"].includes(field)) return undefined;
          // Nothing tells which object it is for: one that has all of these.
          const keys = Object.keys(value);
          if (field === "fields") {
            const object = known.objects.find(({ fields }) =>
              keys.every((key) => fields.some((one) => one.key === key)),
            );
            return object && fieldLines(object, constantsIn(value), known).join(", ");
          }
          const schema = known.schemas.find(
            ({ target, fields }) =>
              target && keys.every((key) => fields.some((one) => one.key === key)),
          );
          return schema?.target
            ? propertyLines(schema.target, constantsIn(value), known).join(", ")
            : undefined;
        },
      },
    };
  },
};
