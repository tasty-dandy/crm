/** A form while it is set. */
import { ApiError } from "../../api/error.ts";
import type { Labels } from "../../api/types/Labels.ts";
import type { Language } from "../../api/types/Language.ts";
import type { PublicFormField } from "../../api/types/PublicFormField.ts";
import type { PublicFormInput } from "../../api/types/PublicFormInput.ts";
import type { PublicFormObject } from "../../api/types/PublicFormObject.ts";
import type { PublicFormQuestion } from "../../api/types/PublicFormQuestion.ts";
import type { PublicFormView } from "../../api/types/PublicFormView.ts";
import { objectKeyFor } from "../schemas/keys.ts";

/** Of its key: that of its event is made from it. */
const MAX_KEY = 30;

/** The key of a form, empty until it has a name in English. */
export const formKeyOf = (labels: Labels) =>
  labels.en?.trim() ? objectKeyFor(labels.en).slice(0, MAX_KEY).replace(/_+$/, "") : "";

export const inputOf = (form: PublicFormView): PublicFormInput => ({
  labels: form.labels,
  object: form.object,
  rule: form.rule,
  questions: form.questions,
  presets: form.presets,
  languages: form.languages,
  thanks: form.thanks,
  page: form.page,
  closed: form.closed,
  consent: form.consent,
  campaign: form.campaign,
});

/** About these records, it asks what a new one needs, and finds one by its first rule. */
export function aboutObject(draft: PublicFormInput, to: PublicFormObject): PublicFormInput {
  const needed = to.fields.filter(({ needed }) => needed);
  const first = needed.length > 0 ? needed : to.fields.slice(0, 1);
  return {
    ...draft,
    object: to.object,
    rule: to.rules[0]?.key ?? null,
    questions: first.map(({ field }) => ({ field, required: true })),
    presets: {},
  };
}

export const EMPTY: PublicFormInput = {
  labels: {},
  object: "",
  rule: null,
  questions: [],
  presets: {},
  languages: [],
  campaign: false,
};

/** What a form neither asks nor gives yet. */
export const freeFields = (fields: PublicFormField[], { questions, presets }: PublicFormInput) =>
  fields.filter(({ field }) => !(field in presets) && !questions.some((one) => one.field === field));

/** What a new record needs, and that nothing surely gives. */
export const lackingIn = (fields: PublicFormField[], { questions, presets }: PublicFormInput) =>
  fields.filter(
    ({ field, needed }) =>
      needed && !(field in presets) && !questions.some((one) => one.field === field && one.required),
  );

/** One place up or down. */
export function moved<T>(items: T[], rank: number, by: -1 | 1): T[] {
  const to = rank + by;
  if (to < 0 || to >= items.length) return items;
  return items.with(rank, items[to]!).with(to, items[rank]!);
}

/** `null` once nothing is written in any language. */
export const written = (labels: Labels): Labels | null =>
  Object.values(labels).some((text) => text.trim() !== "") ? labels : null;

export const withQuestion = (
  draft: PublicFormInput,
  rank: number,
  changes: Partial<PublicFormQuestion>,
): PublicFormInput => ({
  ...draft,
  questions: draft.questions.map((one, index) => (index === rank ? { ...one, ...changes } : one)),
});

/** The languages of a form: that of the company, then those that were chosen. */
export const languagesIn = (own: Language, { languages }: Pick<PublicFormInput, "languages">) => [
  own,
  ...languages.filter((one) => one !== own),
];

/** What the editor shows beside what it is about. Anything else is told at the bottom. */
export function isToldBeside(error: unknown): boolean {
  const field = error instanceof ApiError ? error.field : null;
  return (
    field !== null &&
    /^(labels\.|(object|rule|page)$|(thanks|closed|consent\.text|presets)\.|questions\[\d+\]\.)/.test(field)
  );
}

const escaped = (text: string) =>
  text.replaceAll("&", "&amp;").replaceAll('"', "&quot;").replaceAll("<", "&lt;");

/**
 * To paste in the page of another site. Its address comes along: it says where the visitor is,
 * and the campaign that brought them.
 */
export function embedCode(address: string, name: string, questions: number): string {
  const height = 260 + 100 * questions;
  return `<iframe src="${escaped(address)}" title="${escaped(name)}" referrerpolicy="no-referrer-when-downgrade" style="width:100%;height:${height}px;border:0"></iframe>`;
}
