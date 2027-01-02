/** What a visitor types, made into what is sent. */
import type { Labels } from "../api/types/Labels.ts";
import type { Language } from "../api/types/Language.ts";
import type { PublicFormAsked } from "../api/types/PublicFormAsked.ts";

/** As it is typed: a text, a box, or the boxes that are ticked. */
export type Typed = string | boolean | string[];

export const nothingIn = ({ type, multiple }: PublicFormAsked): Typed =>
  multiple ? [] : type === "boolean" ? false : "";

/** « 1 234,5 » is a number, in most languages. What is not one is sent as it is, and refused. */
function numberIn(text: string): number | string {
  const plain = text.replaceAll(/[\s\u00a0\u202f]/g, "").replace(",", ".");
  return /^[+-]?\d+(\.\d+)?$/.test(plain) ? Number(plain) : text;
}

/** Without what is left empty. */
export function answersOf(
  questions: PublicFormAsked[],
  typed: Record<string, Typed>,
): Record<string, unknown> {
  const all: Record<string, unknown> = {};
  for (const question of questions) {
    const value = typed[question.field] ?? nothingIn(question);
    if (typeof value === "string") {
      if (value.trim() === "") continue;
      all[question.field] = question.type === "number" ? numberIn(value.trim()) : value;
    } else if (value === true || (Array.isArray(value) && value.length > 0)) {
      all[question.field] = value;
    }
  }
  return all;
}

/** The first one that the visitor reads, or that of the company. */
export function languageFor(offered: Language[], read: readonly string[]): Language {
  for (const one of read) {
    const found = offered.find((language) => language === one.slice(0, 2).toLowerCase());
    if (found) return found;
  }
  return offered[0]!;
}

/** What is not translated is in the language of the company. */
export const said = (labels: Labels, language: Language, offered: Language[]): string =>
  labels[language] ?? labels[offered[0]!] ?? Object.values(labels)[0] ?? "";

/** `utm_source`, `utm_medium` and `utm_campaign`, of the first address that has some. */
export function campaignIn(...addresses: string[]): (string | null)[] {
  for (const address of addresses) {
    const query = URL.canParse(address) ? new URL(address).searchParams : new URLSearchParams();
    const all = ["source", "medium", "campaign"].map((name) => query.get(`utm_${name}`));
    if (all.some(Boolean)) return all;
  }
  return [];
}
