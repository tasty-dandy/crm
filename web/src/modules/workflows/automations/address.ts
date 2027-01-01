import { MODULE } from "../../widgets/roundTrip.ts";

export const AUTOMATIONS_PATH = "objets/automatismes";
export const automationPath = (id: string) => `${AUTOMATIONS_PATH}/${id}`;
const inModule = (path: string, module: string) =>
  `${path}?${new URLSearchParams({ [MODULE]: module })}`;
export const newAutomationPath = (module: string) =>
  inModule(`${AUTOMATIONS_PATH}/nouveau`, module);
/** The table of those of a module. */
export const itsAutomationsPath = (module: string) => inModule(AUTOMATIONS_PATH, module);
