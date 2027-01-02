import { useQuery } from "@tanstack/react-query";
import { useContext, useEffect, useMemo, useRef, useState } from "react";
import { Link, Navigate, NavLink, Outlet, useParams } from "react-router";
import { ApiError, isRefused } from "../api/error.ts";
import { useToken } from "../api/session.ts";
import type { TenantAccess } from "../api/types/TenantAccess.ts";
import { EntryBlocked, LoadFailure, Loading, usePageTitle } from "../ui/controls.tsx";
import { Icon } from "../ui/Icon.tsx";
import { Avatar, IconTile, LetterTile } from "../ui/tiles.tsx";
import { MY_PROFILE_PAGE } from "./Absence.tsx";
import { API_ACCESS_PAGE, MANAGE_CONNECTIONS, opensApiAccess } from "./apiAccess.ts";
import { Entrance } from "./Entrance.tsx";
import { CodeMissing, ProviderOnly } from "./Barred.tsx";
import { MainMenu } from "./MainMenu.tsx";
import { type Branch, branches, inOrder } from "./menu.ts";
import { type MenuItem, Modules, type ScreenModule, useModules } from "./module.ts";
import { GeneralLink, Moved, ToOwnAddress } from "./moves.tsx";
import { BackupCodeUsed, MySignInLink } from "./MySignIn.tsx";
import { Search } from "./search/Search.tsx";
import { accessQuery, profileQuery, signInPageQuery, useRefresh } from "./queries.ts";
import { WithTerms } from "./TermsToAccept.tsx";
import { TenantSignIn } from "./SignIn.tsx";
import { basePath, usePlace } from "./site.ts";
import { CopyBand } from "./SettingsLock.tsx";
import { SignOutButton } from "./SignOutButton.tsx";
import { TenantSpaceNote } from "./SpaceNote.tsx";
import { CurrentTenant, isAllowed, useTenant } from "./tenant.ts";
import { t } from "../i18n/index.ts";
import { browserCulture, cultureIn } from "./culture.ts";
import { LanguageChoice } from "./LanguageChoice.tsx";
import { WithSimilarWarning } from "../modules/records/SimilarRecords.tsx";
import { WithViewsWarning } from "./ViewReaders.tsx";
import { WithCulture } from "./WithCulture.tsx";
import { WithSavePlace } from "../ui/Saving.tsx";

/** Between two looks at the rights, and at the space left. */
const LOOK = 60_000;
/** The same while nobody can write: it does not last. */
const PAUSED = 3_000;

/** Everything under the address of a tenant. */
export function TenantShell({ modules }: { modules: ScreenModule[] }) {
  const place = usePlace();
  const params = useParams();
  const token = useToken();
  const slug = place.slug ?? params["slug"]!.toLowerCase();
  if (!place.slug && place.site.host) return <ToOwnAddress slug={slug} />;
  if (token) {
    return (
      <WithTerms>
        <SignedIn slug={slug} modules={modules} />
      </WithTerms>
    );
  }
  return (
    <WithCulture culture={browserCulture()}>
      <TenantSignIn slug={slug} />
    </WithCulture>
  );
}

function SignedIn({ slug, modules }: { slug: string; modules: ScreenModule[] }) {
  const profile = useQuery(profileQuery);
  const user = profile.data?.user;
  const known = profile.data?.tenants.find((tenant) => tenant.slug === slug);
  const access = useQuery({
    ...accessQuery(known?.id ?? ""),
    enabled: Boolean(known),
    refetchInterval: ({ state: { data } }) => (data?.updating ? PAUSED : LOOK),
  });
  // The list may still have a tenant that is gone since.
  const refused = access.error instanceof ApiError && [403, 404].includes(access.error.status);
  const { refetch } = profile;
  useEffect(() => {
    if (refused) void refetch();
  }, [refused, refetch]);
  // Stays until the person has kept their backup codes: the company opens before that.
  const [creating, setCreating] = useState<string | null>(null);
  const needsCode = isRefused(access.error, "code_required");
  if (known && needsCode && creating !== known.id) setCreating(known.id);
  const [last, setLast] = useState(known);
  if (known && known !== last) setLast(known);
  const tenant = known && access.data;
  const production = known?.production ?? null;
  const place = usePlace();
  const base = basePath(place, slug);
  const context = useMemo(
    () => (user && tenant ? { user, tenant, production, base } : null),
    [user, tenant, production, base],
  );
  if (profile.error && !profile.data) {
    return (
      <Entrance title="CRM" intro={t.core.tagline}>
        <LoadFailure error={profile.error} retry={() => void profile.refetch()} />
      </Entrance>
    );
  }
  if (!user) return null;
  if (!known) {
    return (
      <WithCulture culture={browserCulture()}>
        <NoAccess slug={slug} copy={last?.slug === slug && last.production ? last.name : null} />
      </WithCulture>
    );
  }
  if (creating === known.id) {
    const enter = async () => {
      await access.refetch();
      setCreating(null);
    };
    return (
      <WithCulture culture={browserCulture()}>
        <CodeMissing name={known.name} onDone={() => void enter()} />
      </WithCulture>
    );
  }
  // Even when it was open: the rule may be new.
  const reason = access.error instanceof ApiError ? access.error.reason : null;
  if (reason?.reason === "provider_required") {
    return (
      <WithCulture culture={browserCulture()}>
        <ProviderOnly name={known.name} slug={slug} provider={reason.provider} />
      </WithCulture>
    );
  }
  if (!context) {
    if (!access.error) return null;
    return (
      <WithCulture culture={browserCulture()}>
        <OutOfReach name={known.name} error={access.error} retry={() => void access.refetch()} />
      </WithCulture>
    );
  }
  return (
    <CurrentTenant value={context}>
      {/* Nothing of a tenant stays on screen when going to another one. */}
      <Shell key={context.tenant.id} modules={modules} />
    </CurrentTenant>
  );
}

function Shell({ modules }: { modules: ScreenModule[] }) {
  const { tenant } = useTenant();
  // Changing it reloads the page: what is being typed is never lost without a word.
  const [shown] = useState(() => ({
    culture: cultureIn(tenant, navigator.languages),
    reference: tenant.culture,
  }));
  return (
    <WithCulture {...shown}>
      <WithViewsWarning>
        <Frame modules={modules} />
      </WithViewsWarning>
    </WithCulture>
  );
}

function Frame({ modules }: { modules: ScreenModule[] }) {
  const { tenant, user, production, can, path } = useTenant();
  const known = useModules(modules);
  const menu = allowedMenu(known, tenant);
  return (
    <div className="shell">
      <MainMenu label={t.core.mainMenu}>
        <GeneralLink
          page="/?choix"
          className="tenant"
          label={t.core.changeTenant(tenant.name)}
        >
          <span aria-hidden="true" className="tile round small ink">
            {tenant.name.charAt(0).toUpperCase()}
          </span>
          <span className="lines grow">
            {production && <span className="muted">{production.name}</span>}
            <span>{tenant.name}</span>
          </span>
          <Icon name="down" />
        </GeneralLink>
        <Search menu={menu} modules={known} />
        <div className="menu">
          {menu.map(({ item, inside }) =>
            inside.length === 0 ? (
              <Entry key={item.path} item={item} />
            ) : (
              <div key={item.name} className="menu-branch">
                {item.title ? (
                  <span className="menu-title">{item.label}</span>
                ) : (
                  <Entry item={item} />
                )}
                <nav className="menu-inside" aria-label={item.label}>
                  {inside.map((one) => (
                    <Entry key={one.path} item={one} />
                  ))}
                </nav>
              </div>
            ),
          )}
        </div>
        <LanguageChoice />
        <div className="person">
          <Avatar name={user.name} size="medium" />
          <span className="lines">
            <strong>{user.name}</strong>
            <NavLink className="link" to={path(MY_PROFILE_PAGE)}>
              {t.members.absence.myProfile}
            </NavLink>
            {(opensApiAccess(can) || tenant.has_connections) && (
              <NavLink className="link" to={path(API_ACCESS_PAGE)}>
                {t.access.title}
              </NavLink>
            )}
            <MySignInLink />
            <SignOutButton />
          </span>
        </div>
      </MainMenu>
      <main>
        <WithSavePlace>
          <CopyBand />
          <BackupCodeUsed />
          <AfterUpdate />
          <TenantSpaceNote />
          <EntryBlocked value={tenant.space?.level === "blocked"}>
            <Modules value={known}>
              <WithSimilarWarning>
                <Outlet />
              </WithSimilarWarning>
            </Modules>
          </EntryBlocked>
        </WithSavePlace>
      </main>
    </div>
  );
}

function Entry({ item }: { item: MenuItem }) {
  const { path } = useTenant();
  return (
    <NavLink to={path(item.path)}>
      <IconTile icon={item.icon} color={item.color} />
      {item.label}
      {Boolean(item.count) && <span className="menu-count">{item.count}</span>}
    </NavLink>
  );
}

const settings = (): MenuItem => ({
  path: "reglages",
  label: t.core.settings,
  icon: "gear",
  color: "teal",
});

function allowedMenu(modules: ScreenModule[], tenant: TenantAccess): Branch[] {
  // The others only find there the page that they have the right to.
  const opens = tenant.is_admin || isAllowed(tenant, MANAGE_CONNECTIONS);
  const items = [...modules.flatMap((module) => module.menu()), ...(opens ? [settings()] : [])];
  return branches(
    inOrder(items).filter(
      ({ permission, hidden }) => !hidden && (!permission || isAllowed(tenant, permission)),
    ),
  );
}

/** The address of the tenant alone leads to the first block of the menu. */
export function FirstPage() {
  const { tenant, path } = useTenant();
  const modules = useContext(Modules);
  if (modules.some(({ waiting }) => waiting)) return <Loading />;
  const [branch] = allowedMenu(modules, tenant);
  const first = branch?.item.title ? branch.inside[0] : branch?.item;
  return first ? <Navigate to={path(first.path)} replace /> : <UnknownPage />;
}

/** This tenant cannot be opened for now: the others still can. */
function OutOfReach({ name, error, retry }: { name: string; error: Error; retry: () => void }) {
  usePageTitle(name);
  return (
    <Entrance title={name} intro={t.core.tagline}>
      <div className="stack tight">
        <LoadFailure error={error} retry={retry} />
        <div className="row apart">
          <GeneralLink page="/?choix">{t.core.seeMyTenants}</GeneralLink>
          <SignOutButton />
        </div>
      </div>
    </Entrance>
  );
}

/** `copy` is the name of the copy that was there just before, if it was one. */
function NoAccess({ slug, copy }: { slug: string; copy: string | null }) {
  // Their company may have changed of address since.
  const page = useQuery(signInPageQuery(slug));
  const gone = page.error && copy;
  usePageTitle(gone ? t.core.copyGone : t.core.noAccess);
  if (page.isPending) return null;
  if (page.data && page.data.slug !== slug) return <Moved from={slug} to={page.data.slug} />;
  if (gone) {
    return (
      <Entrance title={t.core.copyGone} intro={t.core.copyGoneIntro(copy)}>
        <div className="stack tight">
          <p>{t.core.copyGoneHelp}</p>
          <div className="row apart">
            <GeneralLink page="/?choix">{t.core.seeMyTenants}</GeneralLink>
            <SignOutButton />
          </div>
        </div>
      </Entrance>
    );
  }
  return (
    <Entrance title={t.core.noAccess} intro={t.core.noAccessIntro}>
      <div className="stack tight">
        <p>{t.core.noAccessHelp}</p>
        <div className="row apart">
          <GeneralLink page="/?choix">{t.core.seeMyTenants}</GeneralLink>
          <SignOutButton label={t.core.signInOtherwise} />
        </div>
      </div>
    </Entrance>
  );
}

export function UnknownPage() {
  usePageTitle(t.core.unknownPage);
  const { path } = useTenant();
  return (
    <div className="card centered">
      <LetterTile name="?" color="purple" size="large" />
      <h2>{t.core.unknownPageTitle}</h2>
      <Link to={path("")}>{t.core.backHome}</Link>
    </div>
  );
}

/** New settings in production: the forms are no longer the same. */
function AfterUpdate() {
  const { updating } = useTenant().tenant;
  const refresh = useRefresh();
  const before = useRef(updating);
  useEffect(() => {
    if (before.current && !updating) void refresh();
    before.current = updating;
  }, [updating, refresh]);
  return null;
}
