import { pathTo } from "../schemas/objects/place.ts";
import { MODULE } from "../widgets/roundTrip.ts";

/** In the place of an object: what is in an event has the address of what is in a table. */
export const EVENTS = "evenements";
export const eventsPath = `objets/${EVENTS}`;
export const eventPath = (id: string) => pathTo(EVENTS, { kind: "table", table: id });
export const newEventPath = (module?: string) =>
  `${eventsPath}/nouveau${module ? `?${new URLSearchParams({ [MODULE]: module })}` : ""}`;

/** In the place of the id of a date, for one that is being made. */
export const NEW_DATE = "nouvelle";
const DATES = "/dates/";
/** The page of an event, with one of the dates that have it leave beside. */
export const rulePath = (event: string, rule: string) => eventPath(event) + DATES + rule;

/** What follows the address of the events, without the date if there is one. */
export function withoutDate(rest: string): { rest: string; date: string | null } {
  const [before, date, ...more] = rest.split(DATES);
  return date && more.length === 0 ? { rest: before!, date } : { rest, date: null };
}
