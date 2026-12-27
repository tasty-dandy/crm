/** Which language to show. */
import { CULTURES } from "../api/types/catalogue.ts";
import type { Culture } from "../api/types/Culture.ts";
import type { TenantAccess } from "../api/types/TenantAccess.ts";
import { languageOf, load } from "../i18n/index.ts";

/** The first one the person reads: as they write it, or at least the same language. */
export function bestCulture(open: Culture[], read: readonly string[]): Culture | null {
  for (const asked of read) {
    const found =
      open.find((culture) => culture.toLowerCase() === asked.toLowerCase()) ??
      open.find((culture) => languageOf(culture) === asked.slice(0, 2).toLowerCase());
    if (found) return found;
  }
  return null;
}

/** Outside a tenant. */
export function browserCulture(): Culture {
  return bestCulture(CULTURES, navigator.languages) ?? "fr-FR";
}

type Cultures = Pick<TenantAccess, "culture" | "cultures" | "own_culture">;

/** Of a person in a tenant. Their choice counts again once their language is opened again. */
export function cultureIn({ culture, cultures, own_culture }: Cultures, read: readonly string[]): Culture {
  if (own_culture) return cultures.includes(own_culture) ? own_culture : culture;
  return bestCulture(cultures, read) ?? culture;
}

export async function showIn(culture: Culture, reference: Culture = culture) {
  await load(culture, reference);
  document.documentElement.lang = culture;
}
