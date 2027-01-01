/**
 * The plural of a name, proposed from it. English, French and Spanish come from libraries. None
 * that is light enough for a page is right in German and Italian: only the rules that are sure
 * enough are here, and nothing is proposed for the rest.
 */
import english from "pluralize";
import spanish from "rosaenlg-pluralize-es";
import french from "rosaenlg-pluralize-fr";
import type { Labels } from "../../../api/types/Labels.ts";
import type { Language } from "../../../api/types/Language.ts";

/** What comes after one of them stays as it is: « Bons de commande ». */
const LINKS: Record<Language, RegExp> = {
  fr: /^(?:d['’].+|à|au|aux|avec|chez|contre|de|des|du|en|et|hors|ou|par|pour|sans|sous|sur|vers)$/i,
  en: /^(?:about|at|by|for|from|in|of|on|per|to|under|with|without)$/i,
  es: /^(?:a|al|con|contra|de|del|en|para|por|sin|sobre|y)$/i,
  de: /^(?:am|an|auf|aus|bei|der|des|für|im|in|mit|nach|ohne|und|von|vor|zu|zum|zur)$/i,
  it: /^(?:a|al|alla|con|d['’].+|da|dal|dalla|dell['’].+|di|del|della|dei|delle|e|in|per|senza|su)$/i,
};

/** An adjective agrees with the name that it goes with. In the others, only one word changes. */
const AGREES: readonly Language[] = ["fr", "es", "it"];

function inSpanish(word: string): string {
  const written = { país: "países", orden: "órdenes" }[word];
  if (written) return written;
  // « Tickets », « emails »: words that came from elsewhere.
  if (/(?:[bcfgkmpt]|ail)$/.test(word)) return `${word}s`;
  return spanish(word);
}

function inItalian(word: string): string {
  if (/(?:[àèìòù]|[^aeiou])$/.test(word)) return word;
  if (/[cg]a$/.test(word)) return `${word.slice(0, -1)}he`;
  if (/[^aeiou][cg]ia$/.test(word)) return `${word.slice(0, -2)}e`;
  if (word.endsWith("a")) return `${word.slice(0, -1)}e`;
  if (word.endsWith("io")) return word.slice(0, -1);
  if (word.endsWith("go")) return `${word.slice(0, -1)}hi`;
  if (/[^aeiou]co$/.test(word)) return `${word.slice(0, -1)}hi`;
  return `${word.slice(0, -1)}i`;
}

/** Empty when nothing is sure. */
function inGerman(word: string): string {
  if (/(?:ung|heit|keit|schaft|tät|ion|enz|anz|ei|ur)$/.test(word)) return `${word}en`;
  if (word.endsWith("in") && word.length > 5) return `${word}nen`;
  if (/(?:chen|lein|ler|ner|ter|ger|ber|mer)$/.test(word)) return word;
  if (word.endsWith("e")) return `${word}n`;
  if (/(?:et|[aoy])$/.test(word)) return `${word}s`;
  return "";
}

const RULES: Record<Language, (word: string) => string> = {
  fr: french,
  en: (word) => english.plural(word),
  es: inSpanish,
  de: inGerman,
  it: inItalian,
};

/** « TVA », « N° 2 » and « après-vente » never change. */
const isFixed = (word: string) => !/^\p{L}?[\p{Ll}]+$/u.test(word) || word.length < 2;

export function pluralOf(name: string, language: Language): string {
  const words = name.trim().split(/\s+/).filter(Boolean);
  const link = words.findIndex((word, index) => index > 0 && LINKS[language].test(word));
  const end = link < 0 ? words.length : link;
  const plurals = words.map((word, index) => {
    const changes = index < end && (AGREES.includes(language) || index === end - 1);
    if (!changes || isFixed(word)) return word;
    // The libraries only know the irregular ones in small letters.
    const small = word[0]!.toLowerCase() + word.slice(1);
    const plural = RULES[language](small);
    return word === small ? plural : plural.charAt(0).toUpperCase() + plural.slice(1);
  });
  return plurals.includes("") ? "" : plurals.join(" ");
}

/** The plurals once a name changed: the one of its language follows it, unless someone wrote it. */
export function followed(plurals: Labels, before: Labels, after: Labels): Labels {
  const next = { ...plurals };
  for (const language of Object.keys(after) as Language[]) {
    const [old, name] = [before[language] ?? "", after[language] ?? ""];
    const plural = plurals[language]?.trim() ?? "";
    if (old === name || (plural !== "" && plural !== pluralOf(old, language))) continue;
    next[language] = pluralOf(name, language);
  }
  return next;
}
