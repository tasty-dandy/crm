import { type ComponentType, lazy, Suspense } from "react";
import type { TransactionStep } from "../../api/types/TransactionStep.ts";
import type { ObjectLook, ScreenModule } from "../../core/module.ts";
import { t } from "../../i18n/index.ts";
import { named, ownName } from "../../i18n/names.ts";
import { Loading } from "../../ui/controls.tsx";
import { missingScreen } from "../../ui/outdated.tsx";
import { useStructure } from "../schemas/objects/queries.ts";
import { useOwnModules } from "../schemas/queries.ts";
import { transactionPath, TRANSACTIONS_PATH } from "./address.ts";
import { useTransactions } from "./queries.ts";

/** It only comes when someone sets a transaction. */
const load = () => import("./TransactionPage.tsx");
const New = lazy(() => load().then((page) => ({ default: page.NewTransaction }), missingScreen));
const Edit = lazy(() => load().then((page) => ({ default: page.EditTransaction }), missingScreen));

const shown = (Page: ComponentType) => (
  <Suspense fallback={<Loading />}>
    <Page />
  </Suspense>
);

const transaction: ObjectLook = { icon: "globe", color: "teal", path: (id) => transactionPath(id) };

/** What the modules do with what other programs send. */
export const transactions: ScreenModule = {
  // Under « Modules ».
  menu: () => [],
  routes: [
    { path: `${TRANSACTIONS_PATH}/nouveau`, element: shown(New) },
    { path: `${TRANSACTIONS_PATH}/:id`, element: shown(Edit) },
  ],
  objects: { transaction },
  useObjects: () => {
    const modules = useOwnModules().data;
    const structure = useStructure().data;
    const services = useTransactions().data;
    return {
      transaction: {
        ...transaction,
        value: (field, value) => {
          if (field === "module") {
            const module = modules?.find(({ key }) => key === value);
            return module && named(module.labels);
          }
          if (field === "service_id") {
            return services?.find((one) => one.service_id === value)?.service ?? undefined;
          }
          if (field !== "steps") return undefined;
          const steps = (value as unknown as TransactionStep[]).map(({ table, action, key, script, missing }) => {
            const its = structure?.tables.find(({ target }) => target === table);
            const name = its ? ownName(its.names) : table;
            const keys = key.length > 0 ? ` (${key.join(" + ")})` : "";
            const { actions, missing: ifMissing, missings } = t.transactions;
            const rows = missing ? `, ${ifMissing}${t.common.colon}${missings[missing]}` : "";
            return `${name}${keys}, ${actions[action]}${rows}\n${script}`;
          });
          return steps.join("\n\n");
        },
      },
    };
  },
};
