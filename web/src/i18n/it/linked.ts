/** The tables that the modules of a company link to objects, and their rows. */
import type fr from "../fr/linked.ts";
import { plural } from "../words.ts";

const linked: typeof fr = {
  /** In the page of a record. */
  add: "Aggiungi una riga",
  adding: (table) => `Aggiungi una riga a «${table}»`,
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

  /** What only some records of an object have. */
  noLonger: "Non si applica più",
  /** Seen, and only changed by others. */
  readOnly: "Sola lettura",
  /** Required, and whoever made the record could not fill it in. */
  toComplete: (specialization, fields, count) =>
    `${specialization}: ${fields} ${count > 1 ? "sono" : "è"} da completare.`,
  followsAgain: "Seguire di nuovo i diritti della scheda?",
  followAnyway: "Seguire la scheda",
  noFieldYet: "Ancora nessun campo.",
  specialization: "Specializzazione",
  newSpecialization: "Nuova specializzazione",
  createSpecialization: "Crea la specializzazione",
  specializationCreated: "La specializzazione è stata creata. Ora aggiunga i suoi campi.",
  specializationOf: (object) => `Specializzazione di «${object}»`,
  /** On the line that leads to it. `guard`: what a record has to meet. */
  onlyIf: (guard) => `se «${guard}»`,
  dashed: "Linea tratteggiata: la specializzazione esiste solo per alcune schede.",
  everyRecord: "Tutte le schede",
  everyRow: "Tutte le righe",
  /** « 42 tickets sur 310. » */
  activeFor: (records, total) => `${records} su ${total}.`,
  changingGuard: (guard) => `Cambiare il guard «${guard}»?`,
  /** `records`: « 10 tickets ». `one`: there is only one. */
  leaving: (records, name, one) =>
    `${records} non ${one ? "avrà" : "avranno"} più «${name}». Ciò che è già compilato viene conservato.`,
  noModuleForIt: (block) =>
    `La specializzazione deve stare in uno dei suoi moduli, e nessuno ha selezionato «${block}» in «Ha bisogno di».`,
  noSuppliedField: "Nessuno: li aggiunge lei",
};
export default linked;
