import { pathToModule } from "../schemas/objects/place.ts";

/** A page that the tenant made, by the key of its screen. */
const OWN = /^m_(.+):page:(.+)$/;

/** Key of the screen of the reports, and where it is seen. */
export const REPORTS = "reports";
export const REPORTS_PATH = "rapports";

/** Address where a page of a module is composed, inside the tenant. */
export const pathToPage = (module: string, key: string) =>
  `${pathToModule(module)}/pages/${encodeURIComponent(key)}`;
/** Of the page that makes one. */
export const pathToNewPage = (module: string) => `${pathToModule(module)}/nouvelle-page`;
/** Of the one that makes a title of the menu. */
export const pathToNewTitle = (module: string) => `${pathToModule(module)}/nouveau-titre`;
/** Where it is seen, from the menu. */
export const pageAt = (module: string, key: string) =>
  ["pages", module, key].map(encodeURIComponent).join("/");

/** Address of the page that arranges a screen, inside the tenant, with a record to show there. */
export function arrangePath(screen: string, record: string | null): string {
  const [, module, key] = OWN.exec(screen) ?? [];
  if (module && key) return pathToPage(module, key);
  const parts = ["personnaliser", screen, ...(record === null ? [] : [record])];
  return parts.map(encodeURIComponent).join("/");
}

/** What a link to a page tells it: the address that it was on, to go back there. */
export interface Linked {
  from: string;
}
