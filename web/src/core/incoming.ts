import type { IncomingError } from "../api/types/IncomingError.ts";
import type { StepFailure } from "../api/types/StepFailure.ts";
import { t } from "../i18n/index.ts";
import { textOf } from "../i18n/messages.ts";
import type { Reason } from "../i18n/words.ts";

/** Why nobody knows what a message is about. `null` when something else is wrong. */
export function identifierProblem(error: IncomingError): string | null {
  const texts = t.journal.errors;
  switch (error.reason) {
    case "identifier_empty":
      return texts.identifier_empty;
    case "identifier_not_simple":
      return texts.identifier_not_simple;
    case "identifier_too_long":
      return texts.identifier_too_long(error.max);
    case "identifier_taken":
      return texts.identifier_taken;
    case "identifier_script":
      return texts.identifier_script(error);
    case "identifier_data":
      return texts.identifier_data;
    case "identifier_too_heavy":
      return texts.identifier_too_heavy;
    default:
      return null;
  }
}

export type StepError = Extract<IncomingError, { reason: "step" }>;

/** What the person who set the transaction calls things. */
export interface StepNames {
  table: string | null;
  /** By the key of a field of this table. */
  field: (key: string) => string;
  /** The record that is archived. */
  record: string | null;
}

/** « Étape 2 (Lignes), élément 3 : la clé trouve plusieurs fiches. » */
export function stepProblem({ step, row, failure }: StepError, names: StepNames): string {
  return t.journal.stepAt(step, names.table, row) + failureText(failure, names);
}

function failureText(failure: StepFailure, { field, record }: StepNames): string {
  const texts = t.journal.steps;
  switch (failure.why) {
    case "script":
      return texts.script(failure);
    case "too_many_rows":
      return texts.too_many_rows(failure.max);
    case "key_empty":
      return texts.key_empty(field(failure.field));
    case "archived":
      return texts.archived(record);
    case "refused": {
      const why = textOf(failure.refusal as unknown as Reason) ?? t.failures.invalid;
      return texts.refused(failure.field === null ? null : field(failure.field), why);
    }
    default:
      return texts[failure.why];
  }
}
