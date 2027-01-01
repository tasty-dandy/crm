import { useTenant } from "../../core/tenant.ts";
import { culture, t } from "../../i18n/index.ts";
import { Family } from "../schemas/objects/Family.tsx";
import { newTransactionPath, transactionPath } from "./address.ts";
import { useTransactions } from "./queries.ts";

/** In « Modules »: what one of them does with the messages of other programs. */
export function ItsTransactions({ module }: { module: string }) {
  const { tenant, can } = useTenant();
  const { data, error } = useTransactions();
  const transactions = (data ?? [])
    .filter((one) => one.module === module)
    .toSorted((a, b) => a.method.localeCompare(b.method, culture));
  return (
    <Family
      id="transactions"
      title={t.transactions.title}
      intro={t.transactions.intro}
      error={error}
      items={
        data &&
        transactions.map(({ id, method, service }) => ({
          key: id,
          label: method,
          detail: service ?? undefined,
          to: transactionPath(id),
        }))
      }
      add={
        can("schemas.create_modules") &&
        !tenant.settings_locked && { label: t.transactions.create, to: newTransactionPath(module) }
      }
    />
  );
}
