import { todayIn } from "./timezones.ts";

/** Where a person says what applications may do for them. */
export const API_ACCESS_PAGE = "acces-api";

/** One of these permissions is enough. For display only: the server checks again. */
export const opensApiAccess = (can: (permission: string) => boolean) =>
  can("api.connect_agent") || can("api.create_key");

/** From there, a person makes a key: what it works with comes back to it. */
export const NEW_KEY_PAGE = `${API_ACCESS_PAGE}/nouvelle-cle`;

export type KeyEndChoice = "days" | "year" | "date" | "never";

/** « 2027-04-01 »: the last day of a key made now, where the tenant is. None without end. */
export function lastDayOf(choice: KeyEndChoice, typed: string, zone: string, now = new Date()) {
  if (choice === "never") return null;
  if (choice === "date") return typed;
  const day = new Date(`${todayIn(zone, now)}T00:00:00Z`);
  const date = day.getUTCDate();
  if (choice === "days") day.setUTCDate(date + 90);
  else {
    day.setUTCFullYear(day.getUTCFullYear() + 1);
    // 29 February: the last day of that month, not the first of the next one.
    if (day.getUTCDate() !== date) day.setUTCDate(0);
  }
  return day.toISOString().slice(0, 10);
}
