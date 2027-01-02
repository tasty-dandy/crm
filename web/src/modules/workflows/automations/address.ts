import { MODULE } from "../../widgets/roundTrip.ts";

export const AUTOMATIONS_PATH = "objets/automatismes";
export const automationPath = (id: string) => `${AUTOMATIONS_PATH}/${id}`;
const inModule = (path: string, module: string) =>
  `${path}?${new URLSearchParams({ [MODULE]: module })}`;
export const newAutomationPath = (module: string) =>
  inModule(`${AUTOMATIONS_PATH}/nouveau`, module);
/** In the address of a new one: the event that starts it, and the type of its records. */
export const EVENT = "evenement";
export const OBJECT = "objet";
export const automationOnPath = (module: string, event: string, object: string) =>
  `${newAutomationPath(module)}&${new URLSearchParams({ [EVENT]: event, [OBJECT]: object })}`;
/** The table of those of a module. */
export const itsAutomationsPath = (module: string) => inModule(AUTOMATIONS_PATH, module);
