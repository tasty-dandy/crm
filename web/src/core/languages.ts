import type { Language } from "../api/types/Language.ts";
import type { TenantAccess } from "../api/types/TenantAccess.ts";
import { languageOf } from "../i18n/index.ts";

/** Languages in which the tenant names things: its own one, then the others. */
export function languagesOf({ culture, cultures }: Pick<TenantAccess, "culture" | "cultures">) {
  return [...new Set([culture, ...cultures].map(languageOf))] as [Language, ...Language[]];
}
