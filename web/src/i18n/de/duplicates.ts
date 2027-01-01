/** The rules that refuse the same record twice, and the archived records like a new one. */
import { plural } from "../words.ts";

export default {
  /** Group of the rules in the grid of an object. */
  title: "Dubletten",
  kind: (table: string) => `Dublettenregel von „${table}“`,
  add: "Neue Dublettenregel",
  create: "Regel erstellen",
  created: (name: string) => `Die Regel „${name}“ ist erstellt.`,
  delete: "Regel löschen",
  deleted: (name: string) => `Die Regel „${name}“ ist gelöscht.`,
  deleting: "Dubletten sind dann wieder möglich. Kein Eintrag ändert sich.",
  together: "Gemeinsam identische Felder",
  togetherHelp: "Ein leeres Feld wird nie verglichen.",
  /** Name of each line, from 1. */
  field: (index: number) => `Feld ${index}`,
  addField: "Feld hinzufügen",
  removeField: "Dieses Feld entfernen",
  comparison: "Vergleich",
  ifDuplicate: "Bei einer Dublette",
  refused: "Der Eintrag wird abgelehnt",
  /** What the rule finds among the records there are. */
  today: "Heute",
  found: "Dubletten",
  chooseFirst: "Wählen Sie zuerst die Felder.",
  none: (records: number) => `Keine Dublette unter ${plural(records, "Eintrag", "Einträgen")}.`,
  some: (count: number) => `${plural(count, "Eintrag ist", "Einträge sind")} doppelt.`,
  correct: "Korrigieren Sie sie zuerst. Dieselbe Prüfung erfolgt vor der Übernahme in die Produktion.",
  /** Above what goes to the production. */
  correctThere: "Korrigieren Sie sie zuerst in der Produktion.",
  /** After the names of the others. */
  hidden: (count: number) => `${plural(count, "Eintrag", "Einträge")}, die Sie nicht sehen`,
  more: "Nur die ersten werden gezeigt.",
  open: "Diesen Eintrag öffnen",
  /** A new record is the same as one that was archived. */
  archived: "Es gibt schon einen archivierten Eintrag",
  /** After its name. */
  archivedOn: (day: string, by: string | null) => `archiviert am ${day}${by ? ` von ${by}` : ""}`,
  same: (fields: string) => `Gleicher Wert: ${fields}`,
  which: "Welcher?",
  anyway: "Trotzdem erstellen",
  copy: "Seine Angaben kopieren",
  restore: "Wiederherstellen",
  anywayHelp: "Ein neuer Eintrag, ohne Verbindung zum alten.",
  copyHelp: "Ihre Eingabe wird mit seinen Angaben ergänzt. Sie prüfen und speichern einen neuen Eintrag.",
  restoreHelp: "Der alte Eintrag kommt mit seinem Verlauf zurück. Ihre Eingabe wird verworfen.",
  abandon: "Den alten Eintrag wiederherstellen?",
  abandonHelp: "Was Sie hier eingegeben haben, geht verloren.",
  copied: (name: string) => `Mit „${name}“ ergänzt. Prüfen Sie und speichern Sie dann: Ein neuer Eintrag wird erstellt.`,
  along: (what: string) => `Wird auch kopiert: ${what}.`,
  leftOut: (what: string) => `Nicht kopiert, weil es diese Auswahl nicht mehr gibt: ${what}.`,
  notRestored: "Dieser Eintrag kann nicht wiederhergestellt werden.",
  /** In a history, before the name of the record. */
  twin: "Identischer archivierter Eintrag",
};
