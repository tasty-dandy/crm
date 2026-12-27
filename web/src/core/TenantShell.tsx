import { useQuery } from "@tanstack/react-query";
import { useMemo } from "react";
import { Link, Navigate, NavLink, Outlet, useParams } from "react-router";
import { useToken } from "../api/session.ts";
import type { TenantAccess } from "../api/types/TenantAccess.ts";
import { LoadFailure, usePageTitle } from "../ui/controls.tsx";
import { Icon } from "../ui/Icon.tsx";
import { Avatar, IconTile, LetterTile } from "../ui/tiles.tsx";
import { Entrance } from "./Entrance.tsx";
import { type MenuItem, Modules, type ScreenModule } from "./module.ts";
import { GeneralLink, Moved, ToOwnAddress } from "./moves.tsx";
import { profileQuery, signInPageQuery } from "./queries.ts";
import { TenantSignIn } from "./SignIn.tsx";
import { basePath, usePlace } from "./site.ts";
import { SignOutButton } from "./SignOutButton.tsx";
import { CurrentTenant, isAllowed, useTenant } from "./tenant.ts";

/** Everything under the address of a tenant. */
export function TenantShell({ modules }: { modules: ScreenModule[] }) {
  const place = usePlace();
  const params = useParams();
  const token = useToken();
  const slug = place.slug ?? params["slug"]!.toLowerCase();
  if (!place.slug && place.site.host) return <ToOwnAddress slug={slug} />;
  return token ? <SignedIn slug={slug} modules={modules} /> : <TenantSignIn slug={slug} />;
}

function SignedIn({ slug, modules }: { slug: string; modules: ScreenModule[] }) {
  const profile = useQuery(profileQuery);
  const user = profile.data?.user;
  const tenant = profile.data?.tenants.find((tenant) => tenant.slug === slug);
  const place = usePlace();
  const base = basePath(place, slug);
  const context = useMemo(
    () => (user && tenant ? { user, tenant, base } : null),
    [user, tenant, base],
  );
  if (profile.error && !profile.data) {
    return (
      <Entrance title="CRM" intro="Vos comptes clients, au même endroit.">
        <LoadFailure error={profile.error} retry={() => void profile.refetch()} />
      </Entrance>
    );
  }
  if (!user) return null;
  if (!context) return <NoAccess slug={slug} />;
  const menu = allowedMenu(modules, context.tenant);
  return (
    <CurrentTenant value={context}>
      <div className="shell">
        <nav aria-label="Menu principal">
          <GeneralLink
            page="/?choix"
            className="tenant"
            label={`${context.tenant.name}, changer d'entreprise`}
          >
            <span aria-hidden="true" className="tile round small ink">
              {context.tenant.name.charAt(0).toUpperCase()}
            </span>
            <span className="grow">{context.tenant.name}</span>
            <Icon name="down" />
          </GeneralLink>
          <div className="menu">
            {menu.map((item) => (
              <NavLink key={item.path} to={`${base}/${item.path}`}>
                <IconTile icon={item.icon} color={item.color} />
                {item.label}
              </NavLink>
            ))}
          </div>
          <div className="person">
            <Avatar name={user.name} size="medium" />
            <span className="lines">
              <strong>{user.name}</strong>
              <SignOutButton />
            </span>
          </div>
        </nav>
        {/* Nothing of a tenant stays on screen when going to another one. */}
        <main key={context.tenant.id}>
          <Modules value={modules}>
            <Outlet />
          </Modules>
        </main>
      </div>
    </CurrentTenant>
  );
}

const SETTINGS: MenuItem = { path: "reglages", label: "Réglages", icon: "gear", color: "teal" };

function allowedMenu(modules: ScreenModule[], tenant: TenantAccess): MenuItem[] {
  return [...modules.flatMap((module) => module.menu), ...(tenant.is_admin ? [SETTINGS] : [])].filter(
    ({ permission }) => !permission || isAllowed(tenant, permission),
  );
}

/** The address of the tenant alone leads to the first block of the menu. */
export function FirstPage({ modules }: { modules: ScreenModule[] }) {
  const { tenant, path } = useTenant();
  const first = allowedMenu(modules, tenant)[0];
  return first ? <Navigate to={path(first.path)} replace /> : <UnknownPage />;
}

function NoAccess({ slug }: { slug: string }) {
  usePageTitle("Accès impossible");
  // Their company may have changed of address since.
  const page = useQuery(signInPageQuery(slug));
  if (page.isPending) return null;
  if (page.data && page.data.slug !== slug) return <Moved from={slug} to={page.data.slug} />;
  return (
    <Entrance title="Accès impossible" intro="Votre connexion n'ouvre pas cette entreprise.">
      <div className="stack tight">
        <p>Demandez une invitation à son administrateur, ou connectez-vous autrement.</p>
        <div className="row apart">
          <GeneralLink page="/?choix">Voir mes entreprises</GeneralLink>
          <SignOutButton label="Se connecter autrement" />
        </div>
      </div>
    </Entrance>
  );
}

export function UnknownPage() {
  usePageTitle("Page introuvable");
  const { path } = useTenant();
  return (
    <div className="card centered">
      <LetterTile name="?" color="purple" size="large" />
      <h2>Cette page n'existe pas</h2>
      <Link to={path("")}>Revenir à l'accueil</Link>
    </div>
  );
}
