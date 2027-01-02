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
import type { Property, Value } from "../../../property-grid/index.ts";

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

/** A name that can be proposed from another one: their languages, and their keys. */
export interface Proposable {
  from: Language;
  to: Language;
  name: string;
  other: string;
}

/**
 * What can be proposed in a grid. For something new (`making`), all the names in other languages.
 * Otherwise only those in English that make a key: a translation is never required, which tells
 * them apart.
 */
export function proposable(
  tenant: Languages,
  properties: Property[],
  making: boolean,
): Proposable[] {
  const [own, ...others] = languagesOf(tenant);
  const typed = new Map(
    properties.flatMap((one) => (one.type === "text" && !one.readOnly ? [[one.key, one]] : [])),
  );
  return [...typed.keys()].flatMap((name) => {
    if (!name.endsWith(`.${own}`)) return [];
    const prefix = name.slice(0, -own.length);
    const pairs = [...new Set([ENGLISH, ...others])].flatMap((to) => {
      const other = prefix + to;
      const there = to === own ? undefined : typed.get(other);
      const wanted = there && (making || (to === ENGLISH && there.required));
      return wanted ? [{ from: own, to, name, other }] : [];
    });
    // Whoever does not think in English starts with their own language.
    const first = own === ENGLISH ? pairs[0] : undefined;
    return first
      ? [...pairs, { from: first.to, to: own, name: first.other, other: name }]
      : pairs;
  });
}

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

/** Of the names, in the words of the server. */
export const LABELS = "labels.";

export const nameValues = (labels: Labels, prefix = LABELS): Record<string, Value> =>
  Object.fromEntries(Object.entries(labels).map(([language, name]) => [prefix + language, name]));

/** The names once this property is changed. `null` when it is not one of them. */
export function renamed(
  labels: Labels,
  key: string,
  value: Value,
  prefix = LABELS,
): Labels | null {
  if (!key.startsWith(prefix)) return null;
  return { ...labels, [key.slice(prefix.length)]: String(value ?? "") };
}
