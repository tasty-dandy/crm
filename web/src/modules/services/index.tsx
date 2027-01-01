import { type ComponentType, lazy, Suspense } from "react";
import type { FilledField } from "../../api/types/FilledField.ts";
import type { ServiceDefinition } from "../../api/types/ServiceDefinition.ts";
import type { ObjectLook, ScreenModule } from "../../core/module.ts";
import { t } from "../../i18n/index.ts";
import { named, ownName } from "../../i18n/names.ts";
import { Loading } from "../../ui/controls.tsx";
import { missingScreen } from "../../ui/outdated.tsx";
import { useStructure } from "../schemas/objects/queries.ts";
import { useOwnModules } from "../schemas/queries.ts";
import { CATEGORIES_PATH, categoryPath, CONTRACTS_PATH, contractPath, fillPath, FILLS_PATH, servicePath, SERVICES_PATH } from "./address.ts";
import { fullName, useServices } from "./queries.ts";
import { ToTable } from "./ToTable.tsx";

/** It only comes when someone sets a service. */
const load = () => import("./ServicePage.tsx");
const New = lazy(() => load().then((page) => ({ default: page.NewService }), missingScreen));
const Edit = lazy(() => load().then((page) => ({ default: page.EditService }), missingScreen));

const loadContract = () => import("./contracts/ContractPage.tsx");
const AddContract = lazy(() => loadContract().then((page) => ({ default: page.NewContract }), missingScreen));
const SeeContract = lazy(() => loadContract().then((page) => ({ default: page.SeeContract }), missingScreen));

const CategoriesPage = lazy(() =>
  import("./categories/CategoriesPage.tsx").then((page) => ({ default: page.CategoriesPage }), missingScreen),
);

const shown = (Page: ComponentType) => (
  <Suspense fallback={<Loading />}>
    <Page />
  </Suspense>
);

const service: ObjectLook = { icon: "globe", color: "purple", path: (id) => servicePath(id) };
const category: ObjectLook = { icon: "check", color: "purple", path: (id) => categoryPath(id) };
const contract: ObjectLook = { icon: "page", color: "purple", path: (id) => contractPath(id) };
const fill: ObjectLook = { icon: "globe", color: "purple", path: (id) => fillPath(id) };

/** The outside services that each company describes in its modules. */
export const services: ScreenModule = {
  // Under « Modules ».
  menu: () => [],
  routes: [
    { path: `${SERVICES_PATH}/nouveau`, element: shown(New) },
    { path: `${SERVICES_PATH}/:id`, element: shown(Edit) },
    { path: `${CONTRACTS_PATH}/nouveau`, element: shown(AddContract) },
    { path: `${CONTRACTS_PATH}/:id`, element: shown(SeeContract) },
    { path: CATEGORIES_PATH, element: shown(CategoriesPage) },
    { path: `${CATEGORIES_PATH}/:id`, element: shown(CategoriesPage) },
    { path: `${FILLS_PATH}/:id`, element: <ToTable /> },
  ],
  objects: { service, service_category: category, service_contract: contract, service_fill: fill, service_access: { icon: "key", color: "purple", path: (id) => servicePath(id) } },
  useObjects: () => {
    const modules = useOwnModules().data;
    const structure = useStructure().data;
    const known = useServices().data;
    const ofModule = (field: string, value: unknown) => {
      if (field !== "module") return undefined;
      const module = modules?.find(({ key }) => key === value);
      return module && named(module.labels);
    };
    return {
      service_contract: { ...contract, value: ofModule },
      service: {
        ...service,
        value: (field, value) => {
          if (field !== "definition") return ofModule(field, value);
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
