import { Navigate, NavLink, Outlet, useLocation } from "react-router";
import { t } from "../i18n/index.ts";
import { LockNote } from "../ui/controls.tsx";
import { IconTile } from "../ui/tiles.tsx";
import { CREATE_MODULES, PAGE as WEBHOOKS_PAGE } from "../modules/webhooks/queries.ts";
import { COMPANY_CONNECTIONS_PAGE, MANAGE_CONNECTIONS } from "./apiAccess.ts";
import { SETTINGS_PAGE, settingsTabs } from "./settingsTabs.ts";
import { useTenant } from "./tenant.ts";

/** What concerns the tenant itself. Each part has its own address. */
export function Settings() {
  const { tenant, path, production, can } = useTenant();
  const { pathname } = useLocation();
  const connections = path(COMPANY_CONNECTIONS_PAGE);
  // The only pages that a role opens: they say themselves who may not see them.
  const isService = pathname.startsWith(`${path(WEBHOOKS_PAGE)}/`) && can(CREATE_MODULES);
  const apart = pathname.startsWith(connections) || isService;
  const isFirst = pathname.replace(/\/$/, "") === path(SETTINGS_PAGE);
  if (!tenant.is_admin && can(MANAGE_CONNECTIONS) && isFirst) {
    return <Navigate to={connections} replace />;
  }
  const tabs = settingsTabs({ isAdmin: tenant.is_admin, isCopy: production !== null, can });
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
          {tabs.map(({ path: to, label }) => (
            <NavLink key={to} to={path(to)} end={to === SETTINGS_PAGE}>
              {label}
            </NavLink>
          ))}
        </nav>
      )}
      <Outlet />
    </div>
  );
}
