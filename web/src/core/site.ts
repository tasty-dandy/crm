import { createContext, useContext } from "react";
import type { Site } from "../api/types/Site.ts";

/** Where the page is open. */
export interface Place {
  site: Site;
  /** Tenant whose own address this is, such as `norelia.yoops.org`. */
  slug: string | null;
}

interface PlaceContext extends Place {
  /** After a change of the settings. */
  update: (change: Partial<Pick<Site, "host" | "sends_emails">>) => void;
}

export const CurrentPlace = createContext<PlaceContext | null>(null);

export function usePlace(): PlaceContext {
  const place = useContext(CurrentPlace);
  if (!place) throw new Error("usePlace is only available once the site is known");
  return place;
}

/** Everything but the address of a tenant counts as the general address. */
export function placeOf(site: Site, { origin, hostname }: { origin: string; hostname: string }): Place {
  const suffix = `.${site.host}`;
  const name = site.host && hostname.endsWith(suffix) ? hostname.slice(0, -suffix.length) : "";
  const own = name !== "" && !name.includes(".") && origin !== site.general;
  return { site, slug: own ? name : null };
}

/** Origin of a tenant under the common host. */
export function tenantOrigin({ host, general }: Site, slug: string): string | null {
  if (!host || !general) return null;
  const { protocol, port } = new URL(general);
  return `${protocol}//${slug}.${host}${port && `:${port}`}`;
}

/** The address of a tenant without its scheme, cut around its short name. */
export function aroundSlug({ host, general }: Site): { before: string; after: string } {
  if (host) return { before: "", after: `.${host}` };
  return { before: `${(general ?? window.location.origin).replace(/^\w+:\/\//, "")}/`, after: "" };
}

/** Start of the paths of a tenant, on its pages. */
export function basePath(place: Place, slug: string): string {
  return place.slug ? "" : `/${slug}`;
}
