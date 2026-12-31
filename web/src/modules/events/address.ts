import { pathTo } from "../schemas/objects/place.ts";
import { MODULE } from "../widgets/roundTrip.ts";

/** In the place of an object: what is in an event has the address of what is in a table. */
export const EVENTS = "evenements";
export const eventsPath = `objets/${EVENTS}`;
export const eventPath = (id: string) => pathTo(EVENTS, { kind: "table", table: id });
export const newEventPath = (module?: string) =>
  `${eventsPath}/nouveau${module ? `?${new URLSearchParams({ [MODULE]: module })}` : ""}`;
