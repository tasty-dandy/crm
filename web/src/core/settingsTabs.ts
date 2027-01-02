import { FEED_PAGE } from "../modules/feed/exposure.ts";
import { RETENTION_PAGE } from "../modules/contacts/Retention.tsx";
import { PAGE as WEBHOOKS_PAGE } from "../modules/webhooks/queries.ts";
import { t } from "../i18n/index.ts";
import { COMPANY_CONNECTIONS_PAGE, MANAGE_CONNECTIONS } from "./apiAccess.ts";
import { EMAILS_PAGE } from "./Emails.tsx";
import { ENVIRONMENTS_PAGE } from "./environments.ts";

export const SETTINGS_PAGE = "reglages";

export interface SettingsTab {
  path: string;
  label: string;
}

interface Asking {
  isAdmin: boolean;
  isCopy: boolean;
  can: (permission: string) => boolean;
}

/** The parts of the settings that someone may open: the tabs, and what the search finds. */
export function settingsTabs({ isAdmin, isCopy, can }: Asking): SettingsTab[] {
  const connections = { path: COMPANY_CONNECTIONS_PAGE, label: t.connections.title };
  if (!isAdmin) return can(MANAGE_CONNECTIONS) ? [connections] : [];
  // A copy is entered with the services of its production, it sends no e-mail, and nobody can
  // be recognised there.
  const ofProduction = [
    { path: `${SETTINGS_PAGE}/connexion`, label: t.providers.title },
    { path: EMAILS_PAGE, label: t.emails.companyTitle },
    { path: RETENTION_PAGE, label: t.contacts.retention.title },
  ];
  return [
    { path: SETTINGS_PAGE, label: t.core.tenantTab },
    { path: `${SETTINGS_PAGE}/membres`, label: t.members.title },
    { path: `${SETTINGS_PAGE}/profils`, label: t.profiles.title },
    { path: `${SETTINGS_PAGE}/roles`, label: t.roles.title },
    { path: `${SETTINGS_PAGE}/equipes`, label: t.teams.title },
    ...(isCopy ? [] : ofProduction),
    { path: FEED_PAGE, label: t.feed.title },
    { path: WEBHOOKS_PAGE, label: t.webhooks.title },
    connections,
    { path: ENVIRONMENTS_PAGE, label: t.environments.title },
    { path: `${SETTINGS_PAGE}/evenements`, label: t.journal.title },
  ];
}
