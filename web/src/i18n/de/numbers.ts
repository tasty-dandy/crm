/** A field that the CRM fills in with a number: its counter, and the rule that writes it. */
import type fr from "../fr/numbers.ts";
import { plural } from "../words.ts";

export default {
  next: "Nächste Nummer, hier",
  advance: "Weiterstellen",
  advanceTitle: "Zähler weiterstellen",
  example: (name) => `Beispiel mit „${name}“`,
  exampleAlone: "Beispiel",
  free: "Ausprobieren verbraucht keine Nummer.",
  nothing: "Nichts: Die Regel ergibt keine Nummer.",
  same: "Diese Regel zählt nicht: Zwei Einträge hätten dieselbe Nummer, und der zweite wird abgelehnt.",
  all: "Alle Zähler",
  none: "Kein Zähler",
  detail: (next) => `nächste: ${next}`,
  given: "Wird beim Speichern vergeben. Nur lesbar.",
  later: "Wird beim Speichern vergeben",
  mark: (name) => `„${name}“ nummerieren?`,
  marked: (count) => `${plural(count, "Eintrag ist schon da. Er erhält eine Nummer", "Einträge sind schon da. Sie erhalten eine Nummer, in der Reihenfolge ihrer Erstellung")}.`,
  go: "Weiter",
} satisfies typeof fr;
