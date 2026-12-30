import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Link } from "react-router";
import { request } from "../api/client.ts";
import type { Customer } from "../api/types/Customer.ts";
import type { CustomerTenant } from "../api/types/CustomerTenant.ts";
import type { Profile } from "../api/types/Profile.ts";
import type { Tenant } from "../api/types/Tenant.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { Button, ErrorNote } from "../ui/controls.tsx";
import { size } from "../ui/format.ts";
import { Icon } from "../ui/Icon.tsx";
import { colorOf, LetterTile } from "../ui/tiles.tsx";
import { accessQuery, profileQuery } from "./queries.ts";
import { profileOf } from "./tenant.ts";
import { UnfinishedTenant } from "./UnfinishedTenant.tsx";

/** What the person is in one of their tenants, as soon as it tells it. */
function OwnProfile({ tenant }: { tenant: string }) {
  const { data, error } = useQuery(accessQuery(tenant));
  if (data) return <span className="muted">{profileOf(data)}</span>;
  return <span className="muted">{error ? t.core.outOfReach : "\u00a0"}</span>;
}

const rootOf = (tenant: Tenant) => tenant.production ?? tenant;

/** Each copy after the one that it is a copy of. */
function withCopies(tenants: Tenant[]): Tenant[] {
  const roots = new Map<string, Tenant[]>();
  for (const tenant of tenants) {
    const { id } = rootOf(tenant);
    const group = roots.get(id) ?? [];
    if (tenant.production) group.push(tenant);
    else group.unshift(tenant);
    roots.set(id, group);
  }
  return [...roots.values()].flat();
}

/** In bytes, for those that are known. */
type Sizes = Map<string, number | null>;

const weight = (bytes: number | null | undefined) =>
  typeof bytes === "number" && <span className="muted">{size(bytes)}</span>;

export const goesOn = (profile: Profile | undefined) =>
  profile?.creations.find((tenant) => !tenant.failure);

function OpenTenant({ tenant, bytes }: { tenant: Tenant; bytes?: number | null }) {
  return (
    <Link className="choice" to={`/${tenant.slug}`}>
      <LetterTile name={tenant.name} color={colorOf(tenant.id)} />
      <span className="lines grow">
        <strong>{tenant.name}</strong>
        {tenant.production ? (
          <span className="muted">{t.environments.copyOfThis(tenant.production.name)}</span>
        ) : (
          <OwnProfile tenant={tenant.id} />
        )}
      </span>
      {weight(bytes)}
      <Icon name="right" />
    </Link>
  );
}

/** One of the customer account that the person may not enter, unless they ask. */
function ClosedTenant({
  customer,
  tenant,
  bytes,
}: {
  customer: Customer;
  tenant: CustomerTenant;
  bytes: number | null | undefined;
}) {
  const queryClient = useQueryClient();
  const enter = useAction({
    mutationFn: () =>
      request<Profile>("POST", `/auth/customers/${customer.id}/tenants/${tenant.id}/access`),
    onSuccess: (profile) => {
      queryClient.setQueryData(profileQuery.queryKey, profile);
    },
  });
  return (
    <div className="stack tight">
      <div className="choice">
        <LetterTile name={tenant.name} color={colorOf(tenant.id)} />
        <span className="lines grow">
          <strong>{tenant.name}</strong>
          <span className="muted">
            {tenant.open ? t.customers.mine.noAccess : t.customers.mine.notOpen}
          </span>
        </span>
        {weight(bytes)}
        {tenant.open && (
          <Button
            aria-label={t.customers.mine.letInLabel(tenant.name)}
            busy={enter.isPending}
            onClick={() => enter.mutate()}
          >
            {t.customers.mine.letIn}
          </Button>
        )}
      </div>
      <ErrorNote error={enter.error} />
    </div>
  );
}

/**
 * Those that the person may enter, then those that they are creating. Only those
 * of a customer account if it is given, with the ones that they may not enter.
 */
export function TenantList({
  profile,
  customer,
  sizes,
}: {
  profile: Profile;
  customer?: Customer;
  sizes?: Sizes;
}) {
  const its = customer && new Set(customer.tenants.map(({ id }) => id));
  const isShown = ({ id }: { id: string }) => !its || its.has(id);
  const tenants = withCopies(profile.tenants.filter((tenant) => isShown(rootOf(tenant))));
  const creations = profile.creations.filter(isShown);
  const mine = new Set([...profile.tenants, ...creations].map(({ id }) => id));
  const closed = customer?.tenants.filter(({ id }) => !mine.has(id)) ?? [];
  const inProgress = creations.find((tenant) => !tenant.failure);
  if (tenants.length + creations.length + closed.length === 0) return null;
  return (
    <>
      <h2>{t.core.where}</h2>
      <ul className="stack tight">
        {tenants.map((tenant) => (
          <li key={tenant.id} className={tenant.production ? "under" : undefined}>
            <OpenTenant tenant={tenant} bytes={sizes?.get(tenant.id)} />
          </li>
        ))}
        {customer &&
          closed.map((tenant) => (
            <li key={tenant.id}>
              <ClosedTenant customer={customer} tenant={tenant} bytes={sizes?.get(tenant.id)} />
            </li>
          ))}
        {creations.map((tenant) => (
          <li key={tenant.id}>
            <UnfinishedTenant tenant={tenant} />
          </li>
        ))}
      </ul>
      {inProgress && <p className="muted">{t.core.creationGoesOn(inProgress.name)}</p>}
    </>
  );
}

/** Those that belong to none of the customer accounts of the person. */
export function Elsewhere({ profile }: { profile: Profile }) {
  const known = new Set(
    profile.customers?.flatMap((customer) => customer.tenants.map(({ id }) => id)),
  );
  const tenants = withCopies(profile.tenants.filter((tenant) => !known.has(rootOf(tenant).id)));
  if (tenants.length === 0) return null;
  return (
    <>
      <h2>{t.customers.mine.elsewhere}</h2>
      <ul className="stack tight">
        {tenants.map((tenant) => (
          <li key={tenant.id} className={tenant.production ? "under" : undefined}>
            <OpenTenant tenant={tenant} />
          </li>
        ))}
      </ul>
    </>
  );
}
