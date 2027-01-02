import type { EmailDraft } from "../api/types/EmailDraft.ts";
import type { EmailVariable } from "../api/types/EmailVariable.ts";
import { withKeys, withNames } from "./variables.ts";

type Names = Record<EmailVariable, string>;

const inDraft = (draft: EmailDraft, change: (text: string) => string): EmailDraft => ({
  subject: change(draft.subject),
  body: change(draft.body),
  button: change(draft.button),
});

export const shown = (draft: EmailDraft, names: Names) =>
  inDraft(draft, (text) => withNames(text, names));

export const kept = (draft: EmailDraft, names: Names) =>
  inDraft(draft, (text) => withKeys(text, names));

export const same = (a: EmailDraft, b: EmailDraft) =>
  a.subject === b.subject && a.body === b.body && a.button === b.button;
