import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const objects: Texts["objects"] = {
  title: "Oggetti",
  module: "Modulo",
  itsObjects: "I suoi oggetti",
  /** Those that the tenant made. */
  ownLists: (tenant) => `Elenchi di ${tenant}`,
  diagramOf: (object) => `Diagramma dell'oggetto ${object}`,
  diagramOfList: (list) => `Diagramma dell'elenco ${list}`,
  tableHelp: "Frecce su e giù per scorrere i suoi campi.",
  linkHelp: "Invio per vedere il collegamento.",
  zoomIn: "Ingrandisci",
  zoomOut: "Riduci",
  zoom: (percent) => `${percent}, torna alla dimensione normale`,
  choose: "Scegli",

  table: "Tabella",
  object: "Oggetto",
  part: "Tabella collegata",
  /** Object or linked table: what the CRM guarantees about a table. */
  standard: "Standard",
  list: "Elenco di valori",
  link: "Collegamento",
  nativeField: "Campo del CRM",
  addedBy: (tenant) => `Campo aggiunto da ${tenant}`,
  valueOf: (list) => `Valore dell'elenco ${list}`,

  /** Types of field, in a few letters. */
  kinds: {
    text: "Testo",
    number: "Numero",
    date: "Data",
    boolean: "Sì o no",
    choice: "Scelta",
    url: "Link",
    country: "Paese",
    value: "Elenco",
    group: "Gruppo",
  },

  general: "Generale",
  fields: "Campi",
  links: "Collegamenti",
  translations: "Traduzioni",
  entry: "Inserimento",
  rules: "Regole",
  usage: "Utilizzo",
  itsFields: (count) => `I suoi campi (${count})`,
  archivedFields: "Campi archiviati",
  values: (count) => `Valori (${count})`,
  archivedValues: "Valori archiviati",

  key: "Chiave",
  history: "Cronologia",
  native: "Del CRM",
  added: "Aggiunti",
  several: "Più valori",
  place: "Posizione",
  first: "Per primo",
  after: (name) => `Dopo ${name}`,
  group: "Gruppo",
  filledOn: "Compilato su",
  chosenOn: "Scelto su",
  somewhere: "Almeno una scheda",
  nowhere: "Nessuna scheda",
  unused: "Non usato",
  usedBy: "Usato da",
  noUser: "Nessun campo",
  archivedUser: (user) => `${user} (archiviato)`,
  tree: "Gerarchia",
  partOf: "Fa parte di",
  noParent: "Primo livello",
  field: "Dal campo",
  to: "Verso",

  /** The names given here are already in lower case. */
  count: (count, one, several) => plural(count, one, several),
  per: (one) => `Per ${one}`,
  exactlyOne: (one) => `1 ${one}`,
  oneAtMost: (one) => `1 ${one} al massimo`,
  many: (several) => `Più ${several}`,
  /** At the ends of a link. */
  one: "1",
  manyShort: "n",
  removal: "Se si toglie un valore",
  whenUsed: "Usato",
  isArchived: "Viene archiviato",
  whenUnused: "Non usato",
  isDeleted: "Viene eliminato",
  open: (name) => `Apri ${name}`,

  addField: "Aggiungi un campo",
  newField: "Nuovo campo",
  createField: "Crea il campo",
  fieldCreated: (name) => `Il campo «${name}» è stato creato.`,
  fieldDeleted: (name) => `Il campo «${name}» è stato eliminato.`,
  deleteField: "Elimina il campo",
  fieldUnused: "Nessuna scheda lo usa.",
  fieldArchived: "Campo archiviato: non appare più nelle schede, ma i suoi valori sono conservati.",
  noField: "Nessun campo per ora.",

  addValue: "Aggiungi un valore",
  addValueIn: (name) => `Aggiungi in ${name}`,
  newValue: "Nuovo valore",
  valueCreated: (name) => `«${name}» è stato aggiunto. Ora si può scegliere nelle schede.`,
  valueDeleted: (name) => `Il valore «${name}» è stato eliminato.`,
  deleteValue: "Elimina il valore",
  valueUnused: "Niente lo usa.",
  valueArchived: "Valore archiviato: non è più proposto, ma le schede che lo hanno lo mantengono.",
  branchArchived:
    "Valore archiviato: non è più proposto, e nemmeno ciò che contiene. Le schede che lo hanno lo mantengono.",
  noValue: "Nessun valore per ora.",
  renameHelp: "Il nuovo nome appare ovunque si usi questo valore.",
  moveHelp: "Ciò che contiene lo segue.",
  keepOne: "Deve restare almeno un valore.",

  /** One of a list. */
  oneValue: "valore",
  newList: "Nuovo elenco",
  listName: "Nome dell'elenco",
  listExample: "Esempio: Origini del contatto",
  treeHelp: "Un valore può far parte di un altro.",
  answers: "Risposte",
  oneAnswer: "Una sola",
  severalAnswers: "Più di una",
  answersHelp: "«Più di una» permette di scegliere più valori.",
  listCreated: "Il campo e il suo elenco sono stati creati. Aggiunga ora i valori.",
  /** Asked when something is created, when the company has another language. */
  englishName: "Nome in inglese",
  englishHelp: "Serve a creare la chiave.",
  englishListName: "Nome dell'elenco in inglese",
  listKey: "Chiave dell'elenco",
  keyHelp: "Creata dal nome in inglese. Non cambierà più.",
  topHelp: "«Primo livello» non lo inserisce in nessun altro.",
  atEnd: "Alla fine",
  addInCopy: "Aggiunga il valore in un ambiente di prova, poi lo applichi in produzione.",
  changeInCopy:
    "Le impostazioni della produzione sono bloccate. Modifichi l'elenco in un ambiente di prova, poi lo applichi in produzione.",
  renameListHelp: "Le schede non cambiano.",
  listNameTaken: (name) => `«${name}» esiste già: scelga un altro nome.`,
  listStays: (fields) =>
    fields === 1
      ? "L'elenco resta finché esiste questo campo, anche archiviato."
      : "L'elenco resta finché esistono questi campi, anche archiviati.",
  deleteList: "Elimina l'elenco",
  listUnused: (values) => {
    const lost = values === 1 ? " Anche il suo valore sarà eliminato." : ` Anche i suoi ${values} valori saranno eliminati.`;
    return `Nessun campo usa questo elenco.${values > 0 ? lost : ""}`;
  },
  listDeleted: (name) => `L'elenco «${name}» è stato eliminato.`,
  /** After its last field is deleted. */
  listKept: (name, tenant) => `Il suo elenco «${name}» resta in «Elenchi di ${tenant}».`,
  saved: "Modifiche salvate.",
};
export default objects;
