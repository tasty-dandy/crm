import type { AccountDetail } from "../../api/types/AccountDetail.ts";
import type { AccountInput } from "../../api/types/AccountInput.ts";
import type { Field } from "../../api/types/Field.ts";
import type { SchemaDetail } from "../../api/types/SchemaDetail.ts";
import type { Status } from "../../api/types/Status.ts";
import { type DraftObject, draftsOf, valuesOf } from "../schemas/values.ts";
import { same } from "./changes.ts";
import { OWN_KEYS, type OwnField } from "./labels.ts";

/** What is being typed in the form of an account. */
export type AccountDraft = Record<OwnField, string> & { extended: DraftObject };

export function draftOfAccount(
  account: AccountDetail,
  fields: Field[],
  schemas: SchemaDetail[],
): AccountDraft {
  const own = Object.fromEntries(OWN_KEYS.map((key) => [key, account[key] ?? ""]));
  return {
    ...(own as Record<OwnField, string>),
    extended: draftsOf(fields, account.extended, schemas),
  };
}

export function inputOfDraft(
  draft: AccountDraft,
  fields: Field[],
  schemas: SchemaDetail[],
): AccountInput {
  return {
    name: draft.name,
    status: draft.status as Status,
    registration_number: draft.registration_number || null,
    vat_number: draft.vat_number || null,
    website: draft.website || null,
    phone: draft.phone || null,
    industry: draft.industry || null,
    parent_id: draft.parent_id || null,
    assigned_user_id: draft.assigned_user_id || null,
    extended: valuesOf(
      fields.filter((field) => !field.archived_at),
      draft.extended,
      schemas,
    ),
  };
}

/**
 * Brings someone else's changes into what is being typed. Whatever was
 * touched here is kept; the rest takes their latest value.
 */
export function merge(base: AccountDraft, mine: AccountDraft, theirs: AccountDraft): AccountDraft {
  const pick = <T>(before: T, typed: T, latest: T) => (same(before, typed) ? latest : typed);
  const merged = { ...theirs, extended: { ...theirs.extended } };
  for (const key of OWN_KEYS) merged[key] = pick(base[key], mine[key], theirs[key]);
  for (const key of Object.keys(mine.extended)) {
    merged.extended[key] = pick(base.extended[key], mine.extended[key], theirs.extended[key]);
  }
  return merged;
}

/** Whether a difference is about something also changed in this form. */
export function isTouched(base: AccountDraft, mine: AccountDraft, key: string): boolean {
  if (key.startsWith("extended.")) {
    const property = key.slice("extended.".length);
    return !same(base.extended[property], mine.extended[property]);
  }
  return !same(base[key as OwnField], mine[key as OwnField]);
}
