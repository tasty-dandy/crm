import { type ComponentType, lazy, Suspense } from "react";
import type { ObjectLook, ScreenModule } from "../../core/module.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { Loading, LockNote } from "../../ui/controls.tsx";
import { missingScreen } from "../../ui/outdated.tsx";
import { importPath, IMPORTS_PATH, NEW_IMPORT_PATH, runPath, settingsPath } from "./address.ts";

const RUN = "imports.run";

/** They only come for who imports. */
const List = lazy(() =>
  import("./ImportsPage.tsx").then((page) => ({ default: page.ImportsPage }), missingScreen),
);
const One = lazy(() =>
  import("./ImportPage.tsx").then((page) => ({ default: page.ImportPage }), missingScreen),
);
const New = lazy(() =>
  import("./ImportSettings.tsx").then((page) => ({ default: page.NewImport }), missingScreen),
);
const Edit = lazy(() =>
  import("./ImportSettings.tsx").then((page) => ({ default: page.EditImport }), missingScreen),
);
const Run = lazy(() =>
  import("./RunPage.tsx").then((page) => ({ default: page.RunPage }), missingScreen),
);

function Allowed({ page: Page }: { page: ComponentType }) {
  const { can, tenant } = useTenant();
  if (!can(RUN)) {
    return (
      <LockNote title={t.failures.forbidden}>
        {t.common.askAccess(t.imports.toOpen, tenant.name)}
      </LockNote>
    );
  }
  return (
    <Suspense fallback={<Loading />}>
      <Page />
    </Suspense>
  );
}

const look: ObjectLook = {
  icon: "rows",
  color: "green",
  path: importPath,
  value: (field, value) => {
    if (field === "on_existing") {
      return value === "keep" ? t.imports.onExisting.keep : t.imports.onExisting.update;
    }
    if (field !== "columns" || !Array.isArray(value)) return undefined;
    return value.map((one) => (one as { name: string }).name).join(", ");
  },
};

/** Files of spreadsheets that fill the objects of the tenant. */
export const imports: ScreenModule = {
  menu: () => [
    {
      path: IMPORTS_PATH,
      label: t.imports.title,
      icon: look.icon,
      color: look.color,
      permission: RUN,
    },
  ],
  routes: [
    { path: IMPORTS_PATH, element: <Allowed page={List} /> },
    { path: NEW_IMPORT_PATH, element: <Allowed page={New} /> },
    { path: runPath(":id"), element: <Allowed page={Run} /> },
    { path: importPath(":id"), element: <Allowed page={One} /> },
    { path: settingsPath(":id"), element: <Allowed page={Edit} /> },
  ],
  objects: { import: look },
};
