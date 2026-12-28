import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { Link } from "react-router";
import { request } from "../api/client.ts";
import type { Customer } from "../api/types/Customer.ts";
import type { CustomerUse } from "../api/types/CustomerUse.ts";
import type { Profile } from "../api/types/Profile.ts";
import type { SpaceLevel } from "../api/types/SpaceLevel.ts";
import { t } from "../i18n/index.ts";
import { Button, LinkButton, usePageTitle } from "../ui/controls.tsx";
import { size } from "../ui/format.ts";
import { Icon } from "../ui/Icon.tsx";
import { Avatar, IconTile } from "../ui/tiles.tsx";
import { CUSTOMERS_PAGE } from "./customers.ts";
import { NewTenant } from "./NewTenant.tsx";
import { Gauge } from "./Servers.tsx";
import { GIGABYTE } from "./servers.ts";
import { SignOutButton } from "./SignOutButton.tsx";
import { LEVEL_LOOKS, spaceHelp } from "./SpaceNote.tsx";
import { TenantList } from "./TenantList.tsx";

/** What a customer account has, and its tenants, for whoever administers it. */
export function MyTenants({ profile, customer }: { profile: Profile; customer: Customer }) {
  usePageTitle(t.core.myTenants);
  const { user, tenants, creations, administers_crm } = profile;
  const use = useQuery({
    // Changes with each tenant.
    queryKey: ["customer-use", customer.id, customer.tenants],
    queryFn: () => request<CustomerUse>("GET", `/auth/customers/${customer.id}/use`),
    enabled: customer.limits !== null,
  });
  const level = use.data ? use.data.level : customer.space_level;
  const sizes = new Map(use.data?.tenants.map(({ id, used }) => [id, used]));
  return (
    <div className="shell">
      <nav aria-label={t.core.mainMenu}>
        <div className="tenant">
          <span aria-hidden="true" className="tile round small ink">
            {customer.name.charAt(0).toUpperCase()}
          </span>
          <span className="grow">{customer.name}</span>
        </div>
        <div className="menu">
          <Link to="/?choix" aria-current="page">
            <IconTile icon="building" color="purple" />
            {t.core.myTenants}
          </Link>
          {administers_crm && (
            <Link to="/administration">
              <IconTile icon="gear" color="teal" />
              {t.core.administerCrm}
            </Link>
          )}
        </div>
        <div className="person">
          <Avatar name={user.name} size="medium" />
          <span className="lines">
            <strong>{user.name}</strong>
            <SignOutButton />
          </span>
        </div>
      </nav>
      <main>
        <div className="stack edit">
          <div className="page-title">
            <IconTile icon="building" color="purple" size="large" />
            <h1>{t.core.myTenants}</h1>
          </div>
          {level && (
            <output className={`banner ${LEVEL_LOOKS[level]}`}>
              <span>
                <strong>{t.customers.warnings[level]}</strong>{" "}
                {spaceHelp(level, customer.limits?.space_gb ?? null)}
              </span>
            </output>
          )}
          {customer.limits ? (
            <Resources
              customer={customer}
              limits={customer.limits}
              used={use.data?.used ?? null}
              level={level}
              waiting={use.isPending}
            />
          ) : (
            <section className="card stack tight">
              <Waiting customer={customer} administrator={administers_crm} />
            </section>
          )}
          {tenants.length + creations.length > 0 && <TenantList profile={profile} sizes={sizes} />}
          {customer.limits && (!level || level === "soon_full") && <Creation profile={profile} customer={customer} />}
        </div>
      </main>
    </div>
  );
}

/** Nothing can be created before the customer account gets something to use. */
export function Waiting({
  customer,
  administrator,
}: {
  customer: Customer;
  administrator: boolean;
}) {
  return (
    <>
      <p>
        <span className="chip prospect">{t.core.inPreparation}</span>
      </p>
      {administrator ? (
        <>
          <p>{t.customers.mine.yoursToGive}</p>
          <LinkButton primary to={`${CUSTOMERS_PAGE}/${customer.id}`}>
            {t.customers.allocate}
          </LinkButton>
        </>
      ) : (
        <>
          <p>{t.core.customerCreated}</p>
          <p>{t.core.comeBackLater}</p>
        </>
      )}
    </>
  );
}

type Limits = NonNullable<Customer["limits"]>;

function Resources({
  customer,
  limits,
  used,
  level,
  waiting,
}: {
  customer: Customer;
  limits: Limits;
  used: number | null;
  level: SpaceLevel | null;
  waiting: boolean;
}) {
  const texts = t.customers.mine;
  const space = limits.space_gb === null ? null : limits.space_gb * GIGABYTE;
  return (
    <dl className="halves">
      <div className="card lines">
        <dt className="muted">{texts.tenants}</dt>
        <dd>
          <strong>{texts.countOf(customer.tenants, limits.tenants)}</strong>
        </dd>
      </div>
      <div className="card lines">
        <dt className="muted">{texts.space}</dt>
        <dd>
          <strong>
            {space === null
              ? t.customers.unlimited
              : waiting
                ? "\u00a0"
                : used === null
                  ? t.customers.unknownUse
                  : level
                    ? t.customers.spaceOf(size(used), size(space))
                    : texts.free(size(space - used))}
          </strong>
          {level && space !== null && used !== null && (
            <Gauge used={used} space={space} look={level === "soon_full" ? "full" : "grave"} />
          )}
        </dd>
      </div>
    </dl>
  );
}

function Creation({ profile, customer }: { profile: Profile; customer: Customer }) {
  const { tenants, creations } = profile;
  const [asked, setAsked] = useState(false);
  const max = customer.limits?.tenants ?? null;
  // The person is about to enter it.
  if (creations.some((tenant) => !tenant.failure)) return null;
  if (max !== null && customer.tenants >= max) {
    return <p className="banner info">{t.customers.mine.full(max)}</p>;
  }
  const first = customer.tenants === 0;
  if (!first && !asked) {
    return (
      <div className="row">
        <Button primary onClick={() => setAsked(true)}>
          <Icon name="plus" /> {t.core.createTenant}
        </Button>
      </div>
    );
  }
  return (
    <section className="card stack">
      <h2>{first ? t.customers.mine.first : t.core.createTenant}</h2>
      <NewTenant
        customer={customer.id}
        known={tenants.map((tenant) => tenant.id)}
        onUnfinished={() => setAsked(false)}
        onCancel={first ? undefined : () => setAsked(false)}
      />
    </section>
  );
}
