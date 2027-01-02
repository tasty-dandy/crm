import { type ComponentType, lazy, Suspense } from "react";
import type { FilledField } from "../../api/types/FilledField.ts";
import type { RustDefinition } from "../../api/types/RustDefinition.ts";
import type { ServiceDefinition } from "../../api/types/ServiceDefinition.ts";
import type { ObjectLook, ScreenModule } from "../../core/module.ts";
import { t } from "../../i18n/index.ts";
import { named, ownName } from "../../i18n/names.ts";
import { Loading } from "../../ui/controls.tsx";
import { missingScreen } from "../../ui/outdated.tsx";
import { useStructure } from "../schemas/objects/queries.ts";
import { useOwnModules } from "../schemas/queries.ts";
import { CATEGORIES_PATH, categoryPath, CONTRACTS_PATH, contractPath, fillPath, FILLS_PATH, servicePath, RUST_PATH, rustPath, SERVICES_PATH } from "./address.ts";
import { fullName, rustName, useServices } from "./queries.ts";
import { useRustServices } from "./rust/queries.ts";
import { ToTable } from "./ToTable.tsx";

/** It only comes when someone sets a service. */
const load = () => import("./ServicePage.tsx");
const New = lazy(() => load().then((page) => ({ default: page.NewService }), missingScreen));
const Edit = lazy(() => load().then((page) => ({ default: page.EditService }), missingScreen));

const Rust = lazy(() => import("./rust/RustPage.tsx").then((page) => ({ default: page.RustPage }), missingScreen));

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
const rust: ObjectLook = { icon: "globe", color: "purple", path: (id) => rustPath(id) };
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
    { path: `${RUST_PATH}/:id`, element: shown(Rust) },
    { path: `${CONTRACTS_PATH}/nouveau`, element: shown(AddContract) },
    { path: `${CONTRACTS_PATH}/:id`, element: shown(SeeContract) },
    { path: CATEGORIES_PATH, element: shown(CategoriesPage) },
    { path: `${CATEGORIES_PATH}/:id`, element: shown(CategoriesPage) },
    { path: `${FILLS_PATH}/:id`, element: <ToTable /> },
  ],
  objects: { service, rust_service: rust, service_category: category, service_contract: contract, service_fill: fill, approved_site: { icon: "check", color: "purple" }, service_access: { icon: "key", color: "purple", path: (id) => servicePath(id) } },
  useObjects: () => {
    const modules = useOwnModules().data;
    const structure = useStructure().data;
    const known = useServices().data;
    const inRust = useRustServices().data?.services;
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
          const { effect, method, gives } = value as unknown as ServiceDefinition;
          return [t.services.effects[effect], method, ...gives].join(", ");
        },
      },
      rust_service: {
        ...rust,
        value: (field, value) => {
          if (field !== "definition") return ofModule(field, value);
          const { package: from, version } = value as unknown as RustDefinition;
          return t.rust.ofVersion(from, version);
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
            const found =
              known?.find((one) => fullName(one) === value) ??
              inRust?.find((one) => rustName(one) === value);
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
