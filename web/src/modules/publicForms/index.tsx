import { type ComponentType, lazy, Suspense } from "react";
import type { Labels } from "../../api/types/Labels.ts";
import type { ObjectLook, ScreenModule } from "../../core/module.ts";
import { t } from "../../i18n/index.ts";
import { named, ownName } from "../../i18n/names.ts";
import { languageName } from "../../i18n/words.ts";
import { Loading } from "../../ui/controls.tsx";
import { missingScreen } from "../../ui/outdated.tsx";
import { objectsOf } from "../schemas/objects/model.ts";
import { useStructure } from "../schemas/objects/queries.ts";
import { useOwnModules } from "../schemas/queries.ts";
import { PUBLIC_FORMS_PATH, publicFormPath } from "./address.ts";

/** It only comes when someone sets a form. */
const load = () => import("./FormPage.tsx");
const New = lazy(() => load().then((page) => ({ default: page.NewPublicForm }), missingScreen));
const Edit = lazy(() => load().then((page) => ({ default: page.EditPublicForm }), missingScreen));

const shown = (Page: ComponentType) => (
  <Suspense fallback={<Loading />}>
    <Page />
  </Suspense>
);

const public_form: ObjectLook = { icon: "globe", color: "green", path: (id) => publicFormPath(id) };

/** The forms that anyone can fill in, without an account. */
export const publicForms: ScreenModule = {
  // Under « Modules ».
  menu: () => [],
  routes: [
    { path: `${PUBLIC_FORMS_PATH}/nouveau`, element: shown(New) },
    { path: `${PUBLIC_FORMS_PATH}/:id`, element: shown(Edit) },
  ],
  objects: { public_form, public_form_opening: public_form },
  useObjects: () => {
    const modules = useOwnModules().data;
    const structure = useStructure().data;
    return {
      public_form_opening: public_form,
      public_form: {
        ...public_form,
        value: (field, value) => {
          switch (field) {
            case "module": {
              const module = modules?.find(({ key }) => key === value);
              return module && named(module.labels);
            }
            case "object": {
              const object = structure && objectsOf(structure).find((one) => one.object === value);
              return object && ownName(object.one);
            }
            case "questions":
              return (value as { field: string; labels?: Labels; required: boolean }[])
                .map(({ field: key, labels, required }) =>
                  [labels ? named(labels) : key, required && t.common.required].filter(Boolean).join(", "),
                )
                .join("\n");
            case "presets":
              return Object.entries(value ?? {})
                .map(([key, given]) => key + t.common.colon + String(given))
                .join("\n");
            case "languages":
              return (value as string[]).map(languageName).join(", ");
            case "consent":
              return value ? named((value as { text: Labels }).text) : undefined;
            default:
              return undefined;
          }
        },
      },
    };
  },
};
