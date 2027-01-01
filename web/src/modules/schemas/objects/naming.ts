/**
 * How something new is named: a field, a list or one of its values. Its key comes from its name in
 * English, which is asked too when the company has another language.
 */
import { ApiError } from "../../../api/error.ts";
import type { Labels } from "../../../api/types/Labels.ts";
import type { Language } from "../../../api/types/Language.ts";
import type { TenantAccess } from "../../../api/types/TenantAccess.ts";
import { languagesOf } from "../../../core/languages.ts";
import { t } from "../../../i18n/index.ts";
import type { Property } from "../../../property-grid/index.ts";

type Languages = Pick<TenantAccess, "culture" | "cultures">;

const ENGLISH: Language = "en";

const asksEnglish = (tenant: Languages) => languagesOf(tenant)[0] !== ENGLISH;

/** The other languages of the company, except the one asked with the name. */
export const otherLanguages = (tenant: Languages) =>
  languagesOf(tenant)
    .slice(1)
    .filter((language) => language !== ENGLISH);

/** The name in English, below the one of the company. `prefix`: where the server has the names. */
export function englishName(
  tenant: Languages,
  readOnly: boolean,
  prefix: string,
  label = t.objects.englishName,
): Property[] {
  if (!asksEnglish(tenant)) return [];
  return [
    {
      key: prefix + ENGLISH,
      label,
      group: "general",
      type: "text",
      required: true,
      readOnly,
      ...(!readOnly && { help: t.objects.englishHelp }),
    },
  ];
}

/**
 * Where the name of each name in English that is asked for something new is. A translation is never
 * required: that tells them apart.
 */
export const namesAskedIn = (tenant: Languages, properties: Property[]) =>
  properties.flatMap((property) => {
    if (property.type !== "text" || !property.required || property.readOnly) return [];
    const [own] = languagesOf(tenant);
    if (own === ENGLISH || !property.key.endsWith(`.${ENGLISH}`)) return [];
    const name = property.key.slice(0, -ENGLISH.length) + own;
    return properties.some(({ key }) => key === name) ? [{ name, english: property.key }] : [];
  });

/** Whether a proposal can go there: what someone typed by hand is never replaced. */
export const canPropose = (english: string, proposed: string | null) =>
  english.trim() === "" || english === proposed;

/** The key, empty until there is a name in English. */
export const keyOf = (
  labels: Labels,
  taken: string[],
  make: (label: string, taken: string[]) => string,
) => (labels.en?.trim() ? make(labels.en, taken) : "");

/**
 * The names to send. The one in English only serves for the key when the company does not use this
 * language. It is refused here when missing: the server does not ask for it.
 */
export function namesToSend(tenant: Languages, labels: Labels, prefix: string): Labels {
  const languages = languagesOf(tenant);
  // Without any name at all, the server first asks for the one of the company.
  if (labels[languages[0]]?.trim() && !labels.en?.trim()) {
    throw new ApiError(422, "invalid", prefix + ENGLISH, { reason: "required" });
  }
  return Object.fromEntries(
    Object.entries(labels).filter(([language]) => languages.includes(language as Language)),
  );
}
