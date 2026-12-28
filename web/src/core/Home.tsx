import { useQuery } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";
import { Link, Navigate, useLocation, useNavigate } from "react-router";
import type { Profile } from "../api/types/Profile.ts";
import { useToken } from "../api/session.ts";
import { Button, LoadFailure, usePageTitle } from "../ui/controls.tsx";
import { Icon } from "../ui/Icon.tsx";
import { colorOf, LetterTile } from "../ui/tiles.tsx";
import { Entrance } from "./Entrance.tsx";
import { NewCustomer } from "./NewCustomer.tsx";
import { NewTenant } from "./NewTenant.tsx";
import { accessQuery, profileQuery, setupQuery } from "./queries.ts";
import { Setup } from "./Setup.tsx";
import { AnySignIn } from "./SignIn.tsx";
import { SignOutButton } from "./SignOutButton.tsx";
import { t } from "../i18n/index.ts";
import { roleOf } from "./tenant.ts";
import { UnfinishedTenant } from "./UnfinishedTenant.tsx";

/** Choosing where to work. */
export function Home() {
  const token = useToken();
  return token ? <TenantChoice /> : <Welcome />;
}

function Welcome() {
  const setup = useQuery(setupQuery);
  if (setup.isPending) return null;
  return setup.data?.needed ? <Setup /> : <AnySignIn />;
}

/** What the person is in one of their tenants, as soon as it tells it. */
function Role({ tenant }: { tenant: string }) {
  const { data, error } = useQuery(accessQuery(tenant));
  if (data) return <span className="muted">{roleOf(data)}</span>;
  return <span className="muted">{error ? t.core.outOfReach : "\u00a0"}</span>;
}

/** Between two looks at a creation that goes on. */
const LOOK = 1000;

const goesOn = (profile: Profile | undefined) =>
  profile?.creations.find((tenant) => !tenant.failure);

/** Enters the tenant that the person was waiting for, once it is open. */
function useEnterWhenReady(profile: Profile | undefined) {
  const navigate = useNavigate();
  const awaited = useRef(new Set<string>());
  useEffect(() => {
    if (!profile) return;
    const ready = profile.tenants.find((tenant) => awaited.current.has(tenant.id));
    if (ready) void navigate(`/${ready.slug}`);
    awaited.current = new Set(profile.creations.map((tenant) => tenant.id));
  }, [profile, navigate]);
}

function TenantChoice() {
  const profile = useQuery({
    ...profileQuery,
    refetchInterval: ({ state }) => (goesOn(state.data) ? LOOK : false),
  });
  useEnterWhenReady(profile.data);
  // Without any tenant, there is nothing to choose.
  const nothing = profile.data?.tenants.length === 0 && profile.data.creations.length === 0;
  usePageTitle(nothing ? t.core.welcome : t.core.chooseTenant);
  const [creating, setCreating] = useState(false);
  // Set by the link that changes of tenant.
  const { state, search } = useLocation();
  const asked =
    (state as { choose?: boolean } | null)?.choose || new URLSearchParams(search).has("choix");
  // While it looks again and again, one failure does not matter.
  if (profile.error && !goesOn(profile.data)) {
    return (
      <Entrance title="CRM" intro={t.core.tagline}>
        <LoadFailure error={profile.error} retry={() => void profile.refetch()} />
      </Entrance>
    );
  }
  if (!profile.data) return null;
  const { user, tenants, creations, customers, can_create_tenants } = profile.data;
  const inProgress = goesOn(profile.data);
  if (tenants.length === 1 && creations.length === 0 && !asked) {
    return <Navigate to={`/${tenants[0]!.slug}`} replace />;
  }
  const firstName = user.name.split(" ")[0]!;
  if (nothing && !can_create_tenants && customers) {
    const [customer] = customers;
    return customer ? (
      <Entrance title={customer.name} intro={t.core.newCustomerIntro}>
        <div className="stack">
          <p>
            <span className="chip prospect">{t.core.inPreparation}</span>
          </p>
          <p>{t.core.customerCreated}</p>
          <p>{t.core.comeBackLater}</p>
          <SignOutButton />
        </div>
      </Entrance>
    ) : (
      <Entrance title={t.core.helloNewCustomer(firstName)} intro={t.core.newCustomerIntro}>
        <div className="stack">
          <NewCustomer />
          <SignOutButton />
        </div>
      </Entrance>
    );
  }
  const intro =
    tenants.length > 1
      ? t.core.severalTenants
      : tenants.length === 1
        ? t.core.oneTenant
        : creations.length > 0
          ? t.core.tagline
          : can_create_tenants
            ? t.core.firstTenant
            : t.core.noTenant;
  return (
    <Entrance title={t.core.hello(firstName)} intro={intro}>
      <div className="stack">
        {!nothing && (
          <>
            <h2>{t.core.where}</h2>
            <ul className="stack tight">
              {tenants.map((tenant) => (
                <li key={tenant.id}>
                  <Link className="choice" to={`/${tenant.slug}`}>
                    <LetterTile name={tenant.name} color={colorOf(tenant.id)} />
                    <span className="lines grow">
                      <strong>{tenant.name}</strong>
                      <Role tenant={tenant.id} />
                    </span>
                    <Icon name="right" />
                  </Link>
                </li>
              ))}
              {creations.map((tenant) => (
                <li key={tenant.id}>
                  <UnfinishedTenant tenant={tenant} canRetry={can_create_tenants} />
                </li>
              ))}
            </ul>
            {inProgress && <p className="muted">{t.core.creationGoesOn(inProgress.name)}</p>}
          </>
        )}
        {can_create_tenants &&
          !inProgress &&
          (creating || nothing ? (
            <NewTenant
              known={tenants.map((tenant) => tenant.id)}
              onUnfinished={() => setCreating(false)}
              onCancel={!nothing ? () => setCreating(false) : undefined}
            />
          ) : (
            <Button onClick={() => setCreating(true)}>
              <Icon name="plus" /> {t.core.createTenant}
            </Button>
          ))}
        {can_create_tenants && <Link to="/administration">{t.core.administerCrm}</Link>}
        <SignOutButton />
      </div>
    </Entrance>
  );
}
