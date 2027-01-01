import type { EmailDraft } from "../api/types/EmailDraft.ts";
import type { EmailVariable } from "../api/types/EmailVariable.ts";

/** What a variable is called on the screen, in the language of whoever writes. */
type Names = Record<EmailVariable, string>;

const swap = (text: string, pairs: [string, string][]) => {
  const other = new Map(pairs.map(([from, to]) => [`{${from}}`, `{${to}}`]));
  return text.replace(/\{[^{}]*\}/g, (found) => other.get(found) ?? found);
};

const inDraft = (draft: EmailDraft, change: (text: string) => string): EmailDraft => ({
  subject: change(draft.subject),
  body: change(draft.body),
  button: change(draft.button),
});

/** `{company}` is shown as `{Société}`. */
export function shown(draft: EmailDraft, names: Names): EmailDraft {
  const pairs = Object.entries(names);
  return inDraft(draft, (text) => swap(text, pairs));
}

/** The other way round: what the server keeps does not depend on the screen. */
export function kept(draft: EmailDraft, names: Names): EmailDraft {
  const pairs = Object.entries(names).map(([key, name]): [string, string] => [name, key]);
  return inDraft(draft, (text) => swap(text, pairs));
}

export const same = (a: EmailDraft, b: EmailDraft) =>
  a.subject === b.subject && a.body === b.body && a.button === b.button;
