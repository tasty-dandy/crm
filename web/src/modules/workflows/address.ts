import { MODULE } from "../widgets/roundTrip.ts";

export const WORKFLOWS_PATH = "objets/workflows";
export const workflowPath = (id: string) => `${WORKFLOWS_PATH}/${id}`;
const inModule = (path: string, module: string) =>
  `${path}?${new URLSearchParams({ [MODULE]: module })}`;
export const newWorkflowPath = (module: string) => inModule(`${WORKFLOWS_PATH}/nouveau`, module);
/** The table of those of a module. */
export const itsWorkflowsPath = (module: string) => inModule(WORKFLOWS_PATH, module);
