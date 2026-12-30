import type { Environment } from "../api/types/Environment.ts";
import type { Environments } from "../api/types/Environments.ts";
import type { SettingsVersion } from "../api/types/SettingsVersion.ts";
import { t } from "../i18n/index.ts";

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

/** Whether this copy has settings that the production does not have yet. */
export const isAhead = (copy: Environment, { environments }: Environments) =>
  copy.open && !copy.batch && numberOf(copy) > numberOf(environments[0]);
