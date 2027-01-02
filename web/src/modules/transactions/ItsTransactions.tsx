import { Link } from "react-router";
import { useTenant } from "../../core/tenant.ts";
import { culture, t } from "../../i18n/index.ts";
import { Family } from "../schemas/objects/Family.tsx";
import { servicePage, useWaiting } from "../webhooks/queries.ts";
import { newTransactionPath, transactionPath } from "./address.ts";
import { useTransactionReviews, useTransactions } from "./queries.ts";
import { useModuleLock } from "../schemas/objects/ModuleGrid.tsx";

/** In « Modules »: what one of them does with the messages of other programs. */
export function ItsTransactions({ module }: { module: string }) {
  const { tenant, can, path } = useTenant();
  const { data, error } = useTransactions();
  const deletable = useModuleLock() === null;
  const reviews = useTransactionReviews().data;
  const waiting = (useWaiting().data ?? []).filter(({ offer }) =>
    offer.transactions.some((one) => one.module === module),
  );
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
            deletable,
          };
        })
      }
      add={
        can("schemas.create_modules") &&
        !tenant.settings_locked && { label: t.transactions.create, to: newTransactionPath(module) }
      }
    >
      {waiting.length > 0 && (
        <ul>
          {waiting.map(({ id, name, offer }) => (
            <li key={id}>
              <Link to={path(servicePage(id))}>
                {name} <small>{t.webhooks.copies.toCopy(offer.transactions.length)}</small>
              </Link>
            </li>
          ))}
        </ul>
      )}
    </Family>
  );
}
