import { useQuery } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";
import { Link, Navigate, useLocation, useNavigate, useParams } from "react-router";
import type { Profile } from "../api/types/Profile.ts";
import { useToken } from "../api/session.ts";
import { LinkButton, LoadFailure, usePageTitle } from "../ui/controls.tsx";
import { useCustomerShown } from "./customers.ts";
import { Entrance } from "./Entrance.tsx";
import { MyTenants, Waiting } from "./MyTenants.tsx";
import { NewCustomer } from "./NewCustomer.tsx";
import { settingsOf } from "./NewTenant.tsx";
import { profileQuery, setupQuery } from "./queries.ts";
import { Setup } from "./Setup.tsx";
import { AnySignIn } from "./SignIn.tsx";
import { SignOutButton } from "./SignOutButton.tsx";
import { goesOn, TenantList } from "./TenantList.tsx";
import { t } from "../i18n/index.ts";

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

/** Between two looks at a creation that goes on. */
const LOOK = 1000;

/** Enters the tenant that the person was waiting for, once it is open. */
function useEnterWhenReady(profile: Profile | undefined) {
  const navigate = useNavigate();
  const awaited = useRef(new Set<string>());
  useEffect(() => {
    if (!profile) return;
    const ready = profile.tenants.find((tenant) => awaited.current.has(tenant.id));
    if (ready) void navigate(settingsOf(ready));
    awaited.current = new Set(profile.creations.map((tenant) => tenant.id));
  }, [profile, navigate]);
}

function TenantChoice() {
  const profile = useQuery({
    ...profileQuery,
    refetchInterval: ({ state }) => (goesOn(state.data) ? LOOK : false),
  });
  useEnterWhenReady(profile.data);
  // Whoever arrives with a single tenant enters it at once. Not later: having
  // one, or only one, is then the result of what was done here.
  const [staying, setStaying] = useState(false);
  // Set by the link that changes of tenant.
  const { state, search } = useLocation();
  const { id } = useParams();
  const customer = useCustomerShown(profile.data, id);
  const asked =
    id !== undefined ||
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
  if (id && !customer) return <Navigate to="/?choix" replace />;
  const { tenants, creations } = profile.data;
  if (!staying) {
    if (tenants.length === 1 && creations.length === 0 && !asked) {
      return <Navigate to={`/${tenants[0]!.slug}`} replace />;
    }
    setStaying(true);
  }
  const several = (profile.data.customers?.length ?? 0) > 1;
  const nothing = tenants.length === 0 && creations.length === 0;
  if (customer && (customer.limits || several || !nothing)) {
    return <MyTenants profile={profile.data} customer={customer} />;
  }
  return nothing ? <Newcomer profile={profile.data} /> : <Choice profile={profile.data} />;
}

/** Without any tenant, there is nothing to choose. */
function Newcomer({ profile }: { profile: Profile }) {
  usePageTitle(t.core.welcome);
  const { user, customers, administers_crm } = profile;
  const firstName = user.name.split(" ")[0]!;
  const customer = customers?.[0];
  const administration = administers_crm && (
    <LinkButton primary={!customer} to="/administration">
      {t.core.administerCrm}
    </LinkButton>
  );
  if (customer) {
    return (
      <Entrance title={customer.name} intro={t.core.newCustomerIntro}>
        <div className="stack">
          <Waiting customer={customer} administrator={administers_crm} />
          {administration}
          <SignOutButton />
        </div>
      </Entrance>
    );
  }
  if (administers_crm) {
    return (
      <Entrance title={t.core.hello(firstName)} intro={t.customers.mine.administrator}>
        <div className="stack">
          {administration}
          <h2>{t.customers.mine.own}</h2>
          <p>{t.customers.mine.ownHelp}</p>
          <NewCustomer />
          <SignOutButton />
        </div>
      </Entrance>
    );
  }
  if (customers) {
    return (
      <Entrance title={t.core.helloNewCustomer(firstName)} intro={t.core.newCustomerIntro}>
        <div className="stack">
          <NewCustomer guest />
          <SignOutButton />
        </div>
      </Entrance>
    );
  }
  return (
    <Entrance title={t.core.hello(firstName)} intro={t.core.noTenant}>
      <SignOutButton />
    </Entrance>
  );
}

/** For those who work in tenants without administering a customer account. */
function Choice({ profile }: { profile: Profile }) {
  usePageTitle(t.core.chooseTenant);
  const { user, tenants, administers_crm } = profile;
  const intro =
    tenants.length > 1
      ? t.core.severalTenants
      : tenants.length === 1
        ? t.core.oneTenant
        : t.core.tagline;
  return (
    <Entrance title={t.core.hello(user.name.split(" ")[0]!)} intro={intro}>
      <div className="stack">
        <TenantList profile={profile} />
        {administers_crm && <Link to="/administration">{t.core.administerCrm}</Link>}
        <SignOutButton />
      </div>
    </Entrance>
  );
}
