import { useTenant } from "../../core/tenant.ts";
import { culture, t } from "../../i18n/index.ts";
import { Family } from "../schemas/objects/Family.tsx";
import { newTransactionPath, transactionPath } from "./address.ts";
import { useTransactionReviews, useTransactions } from "./queries.ts";

/** In « Modules »: what one of them does with the messages of other programs. */
export function ItsTransactions({ module }: { module: string }) {
  const { tenant, can } = useTenant();
  const { data, error } = useTransactions();
  const reviews = useTransactionReviews().data;
  const transactions = (data ?? [])
    .filter((one) => one.module === module)
    .toSorted(
      (a, b) =>
        a.method.localeCompare(b.method, culture) ||
        a.contract_version.localeCompare(b.contract_version, culture, { numeric: true }),
    );
  return (
    <Family
      id="transactions"
      title={t.transactions.title}
      intro={t.transactions.intro}
      error={error}
      items={
        data &&
        transactions.map(({ id, method, service, service_id, contract_version: version }) => {
          // With a single version, nobody needs to know which one it is.
          const several = data.some(
            (one) => one.service_id === service_id && one.contract_version !== version,
          );
          const state = reviews?.find((one) => one.id === id)?.state;
          const name = service && (several ? t.transactions.of(service, version) : service);
          const waits = state && state !== "ready" ? t.transactions.review.states[state] : null;
          return {
            key: id,
            label: method,
            detail: [name, waits].filter(Boolean).join(" · ") || undefined,
            to: transactionPath(id),
          };
        })
      }
      add={
        can("schemas.create_modules") &&
        !tenant.settings_locked && { label: t.transactions.create, to: newTransactionPath(module) }
      }
    />
  );
}
