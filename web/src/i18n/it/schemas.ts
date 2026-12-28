import type { Texts } from "../index.ts";

const schemas: Texts["schemas"] = {
  properties: "Proprietà",
  propertiesHelp: (tenant) =>
    `I campi che ${tenant} aggiunge alle schede. Vi appaiono in questo ordine.`,
  toEdit: "Per modificare le proprietà",
  table: "Tabella da personalizzare",
  alreadyThere: (columns) => `Campi già presenti: ${columns}.`,
  types: {
    text: "Testo",
    number: "Numero",
    date: "Data",
    boolean: "Sì o no",
    choice: "Scelta da un elenco",
    object: "Gruppo di campi",
  },
  choices: (names) => `Scelta: ${names}`,
  group: (fields) => `Gruppo: ${fields}`,
  repeatedGroup: (fields) => `Gruppo ripetibile: ${fields}`,
  noField: "nessun campo",
  severalValues: (type) => `${type} (più valori)`,
  andRequired: ", obbligatorio",

  none: "Ancora nessuna proprietà",
  noneHelp: "Aggiunga la prima: bastano un nome e un tipo.",
  actions: "Azioni",
  fieldsOf: (name) => `Campi di ${name}`,
  chooseFields: "Scegli i suoi campi",
  archived: "Proprietà archiviate",
  archivedHelp: "Non appaiono più nelle schede. I loro valori sono conservati.",
  unused: "Nessuna scheda la usa.",
  groupDeletedToo: "Verranno eliminati anche i campi di questo gruppo.",
  deleteProperty: "Elimina la proprietà",
  typeIsFixed: (type) => `Tipo: ${type}. Non si può più cambiare.`,

  possibleChoices: "Scelte possibili",
  choice: (position) => `Scelta ${position}`,
  addChoice: "Aggiungi una scelta",
  removeChoice: (position) => `Rimuovi la scelta ${position}`,

  add: "Aggiungi una proprietà",
  addThis: "Aggiungi la proprietà",
  example: "Esempio: Fatturato",
  typeHelp: "In seguito il tipo non si potrà più cambiare.",
  groupExample:
    "Esempio: delle sedi, con una città e una superficie. Sceglierà i campi subito dopo.",
  repeatable: "Ripetibile in una scheda",
  several: "Più valori possibili",
  groupHelp: "I campi di questo gruppo.",
  repeatedGroupHelp: "I campi di questo gruppo, da compilare per ogni riga aggiunta in una scheda.",

  addTo: (name) => `Aggiungi: ${name}`,
  addRow: "Aggiungi una riga",
  addValue: "Aggiungi un valore",

  /** Lists of types, such as those of the addresses. */
  keepOneType: "Deve restare almeno un tipo.",
  archivedTypes: "Tipi archiviati",
  archivedTypesHelp: "Le schede che li usano li mantengono.",
  newType: "Nuovo tipo",
  addType: "Aggiungi il tipo",
  typeNameHelp: "Il nuovo nome appare ovunque si usi questo tipo.",
  unusedType: "Niente lo usa.",
  deleteType: "Elimina il tipo",
  deletedType: "Tipo eliminato",
};
export default schemas;
