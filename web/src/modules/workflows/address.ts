import { isInside } from "../guards/roundTrip.ts";
import { MODULE } from "../widgets/roundTrip.ts";

export const WORKFLOWS_PATH = "objets/workflows";
export const workflowPath = (id: string) => `${WORKFLOWS_PATH}/${id}`;
const inModule = (path: string, module: string) =>
  `${path}?${new URLSearchParams({ [MODULE]: module })}`;
export const newWorkflowPath = (module: string) => inModule(`${WORKFLOWS_PATH}/nouveau`, module);
/** The table of those of a module. */
export const itsWorkflowsPath = (module: string) => inModule(WORKFLOWS_PATH, module);

/** Where a record that someone adds to those of a workflow goes. */
interface Place {
  /** `id` of the workflow of a record. */
  workflow: string;
  /** Page of this record, inside the tenant. */
  back: string;
}

/** Page that makes one: it then leads back. */
export const addPath = (page: string, { workflow, back }: Place) =>
  `${page}?${new URLSearchParams({ workflow, retour: back })}`;

/** `null` for someone who makes a record for itself. */
export function placeOf(params: URLSearchParams): Place | null {
  const [workflow, back] = [params.get("workflow"), params.get("retour")];
  return workflow && /^[0-9a-f-]+$/i.test(workflow) && back && isInside(back)
    ? { workflow, back }
    : null;
}
