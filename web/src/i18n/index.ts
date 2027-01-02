/**
 * The language of the screens. Everything shown comes from `t`, whose texts are
 * in one folder per language. French is the model: a text missing in another
 * language does not compile.
 *
 * `t` changes with the culture, so constants of a module must not copy it.
 */
import type { Culture } from "../api/types/Culture.ts";
import type { Language } from "../api/types/Language.ts";
import { allBound } from "./french.ts";
import type fr from "./fr/index.ts";

export type Texts = typeof fr;

const LANGUAGES: Record<Language, () => Promise<{ default: Texts }>> = {
  fr: () => import("./fr/index.ts"),
  en: () => import("./en/index.ts"),
  es: () => import("./es/index.ts"),
  de: () => import("./de/index.ts"),
  it: () => import("./it/index.ts"),
};

export let t: Texts;
/** Of the texts, dates, numbers and countries. */
export let culture: Culture = "fr-FR";
/** Of the tenant: every name it gives exists in its language. */
export let reference: Culture = "fr-FR";

export const languageOf = (of: Culture) => of.slice(0, 2) as Language;

const listeners = new Set<() => void>();

export async function load(wanted: Culture, wantedReference: Culture = wanted) {
  const texts = await LANGUAGES[languageOf(wanted)]();
  t = languageOf(wanted) === "fr" ? allBound(texts.default) : texts.default;
  culture = wanted;
  reference = wantedReference;
  for (const listener of listeners) listener();
}

export function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

/** Something that depends on the culture, made once for each. */
export function perCulture<T>(make: (culture: Culture) => T): () => T {
  let made: { culture: Culture; value: T } | null = null;
  return () => {
    if (made?.culture !== culture) made = { culture, value: make(culture) };
    return made.value;
  };
}
