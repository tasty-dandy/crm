/** The tables that the modules of a company link to objects, and their rows. */
import type fr from "../fr/linked.ts";
import { plural } from "../words.ts";

const linked: typeof fr = {
  /** In the page of a record. */
  add: "Zeile hinzufügen",
  adding: (table) => `Zeile zu „${table}“ hinzufügen`,
  editing: (table) => `Zeile von „${table}“ bearbeiten`,
  save: "Zeile speichern",
  empty: "Keine Zeile. Fügen Sie die erste hinzu.",
  noField: "Diese Tabelle hat noch kein Feld.",
  seeFields: "Ihre Felder ansehen",
  /** One with no value. */
  emptyRow: "Leere Zeile",
  removeThis: (row) => `Zeile „${row}“ entfernen`,
  removing: (table) => `Eine Zeile von „${table}“ entfernen?`,
  remove: "Zeile entfernen",

  /** In the history, after the name of who did it. */
  did: {
    added: (table) => `hat eine Zeile zu „${table}“ hinzugefügt`,
    changed: (table) => `hat eine Zeile von „${table}“ geändert`,
    removed: (table) => `hat eine Zeile von „${table}“ entfernt`,
  },
  /** The same among other changes. */
  told: {
    added: (table) => `${table}, Zeile hinzugefügt`,
    changed: (table) => `${table}, Zeile geändert`,
    removed: (table) => `${table}, Zeile entfernt`,
  },
  /** Where a record is no longer as its module has it. */
  otherRows: "andere Zeilen",

  /** In the settings. */
  addTable: "Verknüpfte Tabelle hinzufügen",
  newTable: "Neue verknüpfte Tabelle",
  createTable: "Tabelle anlegen",
  created: "Die Tabelle ist angelegt. Fügen Sie jetzt ihre Felder hinzu.",
  moduleHelp: "Die Tabelle gehört dann zu diesem Modul und geht mit ihm in die Produktion.",
  suppliedFields: (one) => `Die Verknüpfung mit dem Eintrag (${one})`,
  suppliedHistory: (one) => `In dem des Eintrags (${one})`,
  noModule: (block) =>
    `Die Tabelle muss zu einem Ihrer Module gehören, und keines hat „${block}“ unter „Benötigt“ angekreuzt.`,
  yourModules: "Ihre Module",
  uses: "Was es davon verwendet",
  nothing: "Nichts",
  byTable: (table) => `Verknüpfte Tabelle „${table}“`,
  byField: (field, object) => `Feld „${field}“ (${object})`,

  /** What a record brings with it. */
  tables: "Verknüpfte Tabellen",
  row: (index) => `Zeile ${index}`,
  rows: (count) => plural(count, "Zeile", "Zeilen"),
};
export default linked;
