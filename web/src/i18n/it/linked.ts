/** The tables that the modules of a company link to objects, and their rows. */
import type fr from "../fr/linked.ts";
import { plural } from "../words.ts";

const linked: typeof fr = {
  /** In the page of a record. */
  add: "Aggiungi una riga",
  adding: (table) => `Aggiungi una riga a «${table}»`,
  editing: (table) => `Modifica una riga di «${table}»`,
  save: "Salva la riga",
  empty: "Nessuna riga. Aggiunga la prima.",
  noField: "Questa tabella non ha ancora campi.",
  seeFields: "Vedi i suoi campi",
  /** One with no value. */
  emptyRow: "Riga vuota",
  removeThis: (row) => `Rimuovi la riga «${row}»`,
  removing: (table) => `Rimuovere una riga di «${table}»?`,
  remove: "Rimuovi la riga",

  /** In the history, after the name of who did it. */
  did: {
    added: (table) => `ha aggiunto una riga a «${table}»`,
    changed: (table) => `ha modificato una riga di «${table}»`,
    removed: (table) => `ha rimosso una riga di «${table}»`,
  },
  /** The same among other changes. */
  told: {
    added: (table) => `${table}, riga aggiunta`,
    changed: (table) => `${table}, riga modificata`,
    removed: (table) => `${table}, riga rimossa`,
  },
  /** Where a record is no longer as its module has it. */
  otherRows: "altre righe",

  /** In the settings. */
  addTable: "Aggiungi una tabella collegata",
  newTable: "Nuova tabella collegata",
  createTable: "Crea la tabella",
  created: "La tabella è stata creata. Ora aggiunga i suoi campi.",
  moduleHelp: "La tabella starà in questo modulo e andrà in produzione con esso.",
  suppliedFields: (one) => `Il collegamento alla scheda (${one})`,
  suppliedHistory: (one) => `In quella della scheda (${one})`,
  noModule: (block) =>
    `La tabella deve stare in uno dei suoi moduli, e nessuno ha selezionato «${block}» in «Ha bisogno di».`,
  yourModules: "I suoi moduli",
  uses: "Che cosa ne usa",
  nothing: "Niente",
  byTable: (table) => `Tabella collegata «${table}»`,
  byField: (field, object) => `Campo «${field}» (${object})`,

  /** What a record brings with it. */
  tables: "Tabelle collegate",
  row: (index) => `Riga ${index}`,
  rows: (count) => plural(count, "riga", "righe"),
};
export default linked;
