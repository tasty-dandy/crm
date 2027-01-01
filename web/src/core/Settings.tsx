import { Navigate, NavLink, Outlet, useLocation } from "react-router";
import { t } from "../i18n/index.ts";
import { LockNote } from "../ui/controls.tsx";
import { IconTile } from "../ui/tiles.tsx";
import { CREATE_MODULES, PAGE as WEBHOOKS_PAGE } from "../modules/webhooks/queries.ts";
import { FEED_PAGE } from "../modules/feed/exposure.ts";
import { RETENTION_PAGE } from "../modules/contacts/Retention.tsx";
import { COMPANY_CONNECTIONS_PAGE, MANAGE_CONNECTIONS } from "./apiAccess.ts";
import { EMAILS_PAGE } from "./Emails.tsx";
import { ENVIRONMENTS_PAGE } from "./environments.ts";
import { useTenant } from "./tenant.ts";

/** What concerns the tenant itself. Each part has its own address. */
export function Settings() {
  const { tenant, path, production, can } = useTenant();
  const { pathname } = useLocation();
  const connections = path(COMPANY_CONNECTIONS_PAGE);
  // The only pages that a role opens: they say themselves who may not see them.
  const isService = pathname.startsWith(`${path(WEBHOOKS_PAGE)}/`) && can(CREATE_MODULES);
  const apart = pathname.startsWith(connections) || isService;
  const isFirst = pathname.replace(/\/$/, "") === path("reglages");
  if (!tenant.is_admin && can(MANAGE_CONNECTIONS) && isFirst) {
    return <Navigate to={connections} replace />;
  }
  return (
    <div className="stack">
      {!tenant.is_admin && !apart && (
        <LockNote title={t.common.readOnly}>{t.core.settingsLocked(tenant.name)}</LockNote>
      )}
      <div className="page-title">
        <IconTile icon="gear" color="teal" size="large" />
        <h1>{t.core.settings}</h1>
      </div>
      {tenant.is_admin && (
        <nav className="tabs" aria-label={t.core.settings}>
          <NavLink to={path("reglages")} end>
            {t.core.tenantTab}
          </NavLink>
          <NavLink to={path("reglages/membres")}>{t.members.title}</NavLink>
          <NavLink to={path("reglages/profils")}>{t.profiles.title}</NavLink>
          <NavLink to={path("reglages/roles")}>{t.roles.title}</NavLink>
          <NavLink to={path("reglages/equipes")}>{t.teams.title}</NavLink>
          {/* A copy is entered with the services of its production. */}
          {!production && <NavLink to={path("reglages/connexion")}>{t.providers.title}</NavLink>}
          {/* And it sends no e-mail. */}
          {!production && <NavLink to={path(EMAILS_PAGE)}>{t.emails.companyTitle}</NavLink>}
          {/* Nobody can be recognised there either. */}
          {!production && (
            <NavLink to={path(RETENTION_PAGE)}>{t.contacts.retention.title}</NavLink>
          )}
          <NavLink to={path(FEED_PAGE)}>{t.feed.title}</NavLink>
          <NavLink to={path(WEBHOOKS_PAGE)}>{t.webhooks.title}</NavLink>
          <NavLink to={connections}>{t.connections.title}</NavLink>
          <NavLink to={path(ENVIRONMENTS_PAGE)}>{t.environments.title}</NavLink>
          <NavLink to={path("reglages/evenements")}>{t.journal.title}</NavLink>
        </nav>
      )}
      <Outlet />
    </div>
  );
}
