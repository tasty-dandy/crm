/**
 * « Annuler » leads back to where someone was. The page that sends them elsewhere writes its own
 * address in the one it leads to, so that it outlives a reload.
 */
import { isInside } from "../modules/guards/roundTrip.ts";
import { RESUMED } from "./stash.ts";

/** In the address of a page: the one that led there. */
export const ORIGIN = "retour";

/** The same address, telling where it is opened from. Both are inside the tenant. */
export function openedFrom(to: string, from: string | null): string {
  if (from === null) return to;
  const [page, query] = to.split("?");
  const params = new URLSearchParams(query);
  params.set(ORIGIN, from);
  return `${page}?${params}`;
}

/** Where someone is, inside the tenant whose addresses start with `base`. */
export function hereIn(base: string, pathname: string, search: string): string | null {
  if (!pathname.startsWith(base)) return null;
  const params = new URLSearchParams(search);
  // What was kept there is only taken back once.
  params.delete(RESUMED);
  const page = pathname.slice(base.length).replaceAll(":", "%3A");
  const here = params.size > 0 ? `${page}?${params}` : page;
  return isInside(here) ? here : null;
}
