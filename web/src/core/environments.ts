import type { Environment } from "../api/types/Environment.ts";
import type { Environments } from "../api/types/Environments.ts";
import type { SettingsBatch } from "../api/types/SettingsBatch.ts";
import type { SettingsVersion } from "../api/types/SettingsVersion.ts";
import { t } from "../i18n/index.ts";
import { moment } from "../ui/format.ts";

export const ENVIRONMENTS_PAGE = "reglages/environnements";
export const REPOSITORY_PAGE = `${ENVIRONMENTS_PAGE}/depot`;

/** Where someone who is not an administrator ends changing the settings of a copy. */
export const CHANGES_PAGE = "changements";

export const pageOf = ({ id }: { id: string }) => `${ENVIRONMENTS_PAGE}/${id}`;

/** The production bears the name of the tenant: here, what matters is what it is. */
export const environmentName = ({ production_id, name }: Environment) =>
  production_id ? name : t.environments.production;

/** Those without a name were taken as they were in the production. */
export const versionName = ({ number, name }: SettingsVersion) =>
  name ?? (number === 1 ? t.environments.firstVersion : t.environments.asInProduction);

export const numberOf = (one: Environment | undefined) => one?.version?.number ?? 0;

/** Who started to change the settings of a copy, and when. */
export const started = ({ author, connection, opened_at }: SettingsBatch) =>
  t.environments.startedBy(
    author && connection ? t.records.through(author, connection) : author,
    moment(opened_at),
  );

/** Whether this copy has settings that the production does not have yet. */
export const isAhead = (copy: Environment, { environments }: Environments) =>
  copy.open && !copy.batch && numberOf(copy) > numberOf(environments[0]);

/** Long enough to have a new key made by whoever may. */
const WARNED_DAYS = 14;

/** Where a calendar date is: the last day of a key is still a good one. */
export function expiryOf(date: string, now = new Date()): "past" | "soon" | "later" {
  const [year, month, day] = date.split("-").map(Number);
  const today = Date.UTC(now.getFullYear(), now.getMonth(), now.getDate());
  const days = (Date.UTC(year!, month! - 1, day) - today) / 86_400_000;
  if (days < 0) return "past";
  return days <= WARNED_DAYS ? "soon" : "later";
}
