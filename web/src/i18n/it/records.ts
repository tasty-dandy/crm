import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const records: Texts["records"] = {
  record: "La scheda",
  information: "Informazioni",
  propertiesOf: (tenant) => `Proprietà di ${tenant}`,
  fieldsOf: (tenant) => `Campi di ${tenant}`,
  noProperties: "Ancora nessuna.",
  seeProperties: "Vedi le proprietà",
  saveRecord: "Salva la scheda",

  /** The person in charge. */
  noOwner: "Senza responsabile",
  accessClosed: (name) => `${name} (accesso chiuso)`,
  allOwners: "Tutti i responsabili",
  youByDefault: "Lei, per impostazione predefinita.",

  /** Filters about the workflow of the records. */
  measured: {
    any: (what) => `${what}: qualsiasi`,
    not: (what) => `${what}: no`,
    tooLong: "Troppo tempo",
  },
  sort: "Ordina",
  clearFilters: "Cancella i filtri",
  export: {
    title: (name) => `Esporta «${name}»`,
    personal: (count) =>
      `${plural(count, "colonna è contrassegnata «GDPR»", "colonne sono contrassegnate «GDPR»")}. Una volta esportato, il file non segue più i tuoi diritti.`,
    keep: (name) => `Mantieni «${name}»`,
    download: "Scarica",
    making: "Preparazione…",
    tooManyHelp: "Aggiungi un filtro, o chiedi una chiave API per leggere i dati.",
  },
  pages: "Pagine",
  page: (page, pages) => `Pagina ${page} di ${pages}`,
  previous: "Precedente",
  next: "Successiva",
  refineSearch: "Precisi la ricerca per vedere gli altri.",

  asItWas: "La scheda com'era",
  backToToday: "Torna a oggi",
  outOfList: "Questa scheda non appare più nell'elenco.",
  archiveLocked: "Archiviazione riservata.",
  toArchive: "Per archiviare o ripristinare",

  history: "Cronologia",
  seeAtThatTime: "Vedi la scheda in quel momento",
  /** The history of a record, with that of those that it comes from. */
  sources: {
    of: "Su",
    here: "Questa scheda",
    all: "Tutto",
    only: "Solo questa scheda",
    which: "Quale cronologia mostrare",
    /** On a record that others come from: what they are follows. */
    gave: "Ha dato",
  },
  seeOlder: "Vedi le modifiche precedenti",
  created: "ha creato la scheda",
  archived: "ha archiviato la scheda",
  restored: "ha ripristinato la scheda",
  anonymised: "ha anonimizzato la scheda",
  kept: "ha conservato la scheda più a lungo",
  updated: "ha modificato la scheda",
  otherChange: "ha fatto una modifica",
  byUpdate: "Un aggiornamento del CRM",
  bySupport: "L'assistenza del CRM",
  through: (name, connection) => `${name}, tramite ${connection}`,
  bySystem: "Il sistema",
  following: (person) => `In seguito a un'azione di ${person}`,
  broughtBy: (name) => `Dall'importazione «${name}»`,
  empty: "vuoto",
  fieldChanged: "modificato",
  contentChanged: "contenuto modificato",
  deletedProperty: "Una proprietà poi eliminata",

  changedMeanwhile: "Questa scheda è cambiata mentre scriveva",
  changedBy: (people, several) =>
    `${people} ${several ? "hanno" : "ha"} modificato questa scheda mentre scriveva`,
  changedByYouToo: "(modificato anche da Lei: ciò che ha scritto sarà mantenuto)",
  nothingSaved: "Ciò che ha scritto è conservato, ma non è ancora stato salvato nulla.",
  mergeOne: "Accetta la modifica e mantieni ciò che ho scritto",
  mergeSeveral: "Accetta le modifiche e mantieni ciò che ho scritto",
  mergeFirst: "Accetti prima le modifiche indicate in cima alla pagina.",

  items: (count) => plural(count, "elemento", "elementi"),
  /** What a single row of each record has: the billing address. */
  useFor: (field) => `Usa per: ${field}`,
  useThisFor: (row, field) => `${row}: usa per ${field}`,
  goesTo: (field) => `«${field}» passa a`,
  onlyOne: "Una sola riga per scheda: se un'altra ce l'ha, la perde.",
  alwaysOne: "Per toglierlo, spunti un'altra riga.",

  staysInHistory: "Resterà visibile nella cronologia.",

  toChange: "Da cambiare",
  stillToChange: "da cambiare",
  notOffered: "Questo valore non è più proposto.",
  noLongerOffered: (names, count) =>
    count === 1 ? `${names} non è più proposto.` : `${names} non sono più proposti.`,
  quoted: (name) => `«${name}»`,
  fieldRemoved: (name) => `Il campo «${name}» è appena stato rimosso. La Sua scheda non è salvata.`,
  chooseAnother: "Scegli un altro valore",
  chooseAnotherFor: (name) => `Scegli un altro valore: ${name}`,
  mayStillSave: (fields, count) =>
    `Può salvare. ${count === 1 ? "Resta" : "Restano"} da cambiare: ${fields}.`,
};
export default records;
