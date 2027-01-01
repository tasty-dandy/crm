import type { IncomingError } from "../api/types/IncomingError.ts";
import { t } from "../i18n/index.ts";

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
