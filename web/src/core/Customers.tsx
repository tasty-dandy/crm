import { useQuery } from "@tanstack/react-query";
import type { CustomerAccount } from "../api/types/CustomerAccount.ts";
import { t } from "../i18n/index.ts";
import { LinkButton, LoadFailure, Loading, usePageTitle } from "../ui/controls.tsx";
import { moment, size } from "../ui/format.ts";
import { IconTile } from "../ui/tiles.tsx";
import { CUSTOMERS_PAGE, customersQuery } from "./customers.ts";
import { Gauge } from "./Servers.tsx";
import { GIGABYTE } from "./servers.ts";
import { LEVEL_CHIPS } from "./SpaceNote.tsx";

/** Customer accounts. Those that wait for resources come first, then those that lack space. */
export function Customers() {
  usePageTitle(t.customers.title);
  const customers = useQuery(customersQuery);
  return (
    <div className="stack">
      <div className="page-title">
        <IconTile icon="building" color="purple" size="large" />
        <h1>{t.customers.title}</h1>
      </div>
      <p className="muted">{t.customers.intro}</p>
      {!customers.data ? (
        customers.error ? (
          <LoadFailure error={customers.error} retry={() => void customers.refetch()} />
        ) : (
          <Loading />
        )
      ) : customers.data.length === 0 ? (
        <p className="card">{t.customers.none}</p>
      ) : (
        <ul className="stack tight">
          {customers.data.map((customer) => (
            <li key={customer.id} className="card server">
              <Summary customer={customer} />
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

function Summary({ customer }: { customer: CustomerAccount }) {
  const { resources, tenants, used, space_level: level } = customer;
  const space = resources && resources.space_gb !== null && resources.space_gb * GIGABYTE;
  const lacking = level === "full" || level === "blocked";
  const page = `${CUSTOMERS_PAGE}/${customer.id}`;
  return (
    <>
      <div className="lines">
        <h2>{customer.name}</h2>
        <span className="muted">{customer.creator}</span>
        <span className="muted">{moment(customer.created_at)}</span>
      </div>
      {resources ? (
        <span className="lines">
          <span>{t.customers.tenantsOf(tenants, resources.tenants)}</span>
          <span>
            {used === null
              ? t.customers.unknownUse
              : space
                ? t.customers.spaceOf(size(used), size(space))
                : t.servers.used(size(used))}
          </span>
          {space && used !== null && (
            <Gauge used={used} space={space} look={lacking ? "grave" : level ? "full" : ""} />
          )}
          {customer.copy_resources && (
            <span>{t.customers.copies.of(customer.copies.count, customer.copy_resources.copies)}</span>
          )}
          {customer.copies.level && (
            <span>
              <span className={`chip ${LEVEL_CHIPS[customer.copies.level]}`}>
                {t.customers.copies.levels[customer.copies.level]}
              </span>
            </span>
          )}
        </span>
      ) : (
        <span>
          <span className="chip prospect">{t.customers.without}</span>
        </span>
      )}
      {resources ? (
        <span className="lines">
          {level && (
            <span className={`chip ${LEVEL_CHIPS[level]}`}>{t.customers.levels[level]}</span>
          )}
          {lacking ? (
            <LinkButton primary to={page} aria-label={t.customers.addSpaceTo(customer.name)}>
              {t.customers.addSpace}
            </LinkButton>
          ) : (
            <LinkButton to={page} aria-label={t.common.editThis(customer.name)}>
              {t.common.edit}
            </LinkButton>
          )}
        </span>
      ) : (
        <LinkButton primary to={page}>
          {t.customers.allocate}
        </LinkButton>
      )}
    </>
  );
}
