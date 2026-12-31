import { type ComponentType, lazy, Suspense } from "react";
import type { FilledField } from "../../api/types/FilledField.ts";
import type { ServiceDefinition } from "../../api/types/ServiceDefinition.ts";
import type { ObjectLook, ScreenModule } from "../../core/module.ts";
import { t } from "../../i18n/index.ts";
import { named, ownName } from "../../i18n/names.ts";
import { LoadFailure, Loading } from "../../ui/controls.tsx";
import { useStructure } from "../schemas/objects/queries.ts";
import { useOwnModules } from "../schemas/queries.ts";
import { fillPath, FILLS_PATH, servicePath, SERVICES_PATH } from "./address.ts";
import { fullName, useServices } from "./queries.ts";
import { ToTable } from "./ToTable.tsx";

/** It only comes when someone sets a service. */
const load = () => import("./ServicePage.tsx");
/** The program may have changed since this page was opened. */
const failed = (error: unknown) => ({
  default: () => <LoadFailure error={error} retry={() => location.reload()} />,
});
const New = lazy(() => load().then((page) => ({ default: page.NewService }), failed));
const Edit = lazy(() => load().then((page) => ({ default: page.EditService }), failed));

const shown = (Page: ComponentType) => (
  <Suspense fallback={<Loading />}>
    <Page />
  </Suspense>
);

const service: ObjectLook = { icon: "globe", color: "purple", path: (id) => servicePath(id) };
const fill: ObjectLook = { icon: "globe", color: "purple", path: (id) => fillPath(id) };

/** The outside services that each company describes in its modules. */
export const services: ScreenModule = {
  // Under « Modules ».
  menu: () => [],
  routes: [
    { path: `${SERVICES_PATH}/nouveau`, element: shown(New) },
    { path: `${SERVICES_PATH}/:id`, element: shown(Edit) },
    { path: `${FILLS_PATH}/:id`, element: <ToTable /> },
  ],
  objects: { service, service_fill: fill, service_access: { icon: "key", color: "purple", path: (id) => servicePath(id) } },
  useObjects: () => {
    const modules = useOwnModules().data;
    const structure = useStructure().data;
    const known = useServices().data;
    return {
      service: {
        ...service,
        value: (field, value) => {
          if (field === "module") {
            const module = modules?.find(({ key }) => key === value);
            return module && named(module.labels);
          }
          if (field !== "definition") return undefined;
          const { effect, method, address, outputs } = value as unknown as ServiceDefinition;
          const kept = outputs.map(({ labels }) => named(labels));
          return [t.services.effects[effect], `${method} ${address}`, ...kept].join(", ");
        },
      },
      service_fill: {
        ...fill,
        value: (field, value) => {
          if (field === "target") {
            const table = structure?.tables.find(({ target }) => target === value);
            return table && ownName(table.names);
          }
          if (field === "service") {
            const found = known?.find((one) => fullName(one) === value);
            return found && named(found.labels);
          }
          if (field !== "fields") return undefined;
          return (value as unknown as FilledField[])
            .map((one) => `${one.field} ← ${one.output}`)
            .join(", ");
        },
      },
    };
  },
};
