/**
 * Someone choosing an event in a workflow can make the one that is missing on the way: its page then
 * leads back there, with it. Where to go is in the address, so that it outlives a reload.
 */
import { isInside } from "../guards/roundTrip.ts";
import { MODULE } from "../widgets/roundTrip.ts";
import { eventsPath } from "./address.ts";

const WORKFLOW = "workflow";

export interface EventTrip {
  /** Key of the module that gets it. */
  module: string;
  /** Key of the workflow that asked for it. */
  workflow: string;
  /** What it was looked for under. */
  name: string;
  /** Where it was asked for, inside the tenant. */
  back: string;
  /** Name of this place. */
  from: string;
}

/** What the page that asked for it finds in the state of its address. */
export interface MadeEvent {
  /** `event.part_received`. */
  event?: string;
}

/** The key of an event says where it comes from, as the server makes it. `own`: its own part. */
export const fullKey = (module: string, workflow: string | null, own: string) =>
  module && own ? [module, ...(workflow ? [workflow] : []), own].join(".") : "";

/** Address of the page that makes an event, then leads back. */
export const newEventPath = ({ module, workflow, name, back, from }: EventTrip) =>
  `${eventsPath}/nouveau?${new URLSearchParams({ [MODULE]: module, [WORKFLOW]: workflow, nom: name, retour: back, depuis: from })}`;

/** `null` for someone who comes from « Modules ». */
export function eventTripOf(params: URLSearchParams): EventTrip | null {
  const [module, back, from] = [MODULE, "retour", "depuis"].map((name) => params.get(name));
  if (!module || !back || !from || !isInside(back)) return null;
  return { module, workflow: params.get(WORKFLOW) ?? "", name: params.get("nom") ?? "", back, from };
}
