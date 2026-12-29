import type { Texts } from "../index.ts";

const schemas: Texts["schemas"] = {
  toEdit: "Per modificare le proprietà",
  types: {
    text: "Testo",
    number: "Numero",
    date: "Data",
    boolean: "Sì o no",
    choice: "Scelta da un elenco",
    object: "Gruppo di campi",
  },

  groupDeletedToo: "Verranno eliminati anche i campi di questo gruppo.",

  possibleChoices: "Scelte possibili",
  choice: (position) => `Scelta ${position}`,
  addChoice: "Aggiungi una scelta",
  removeChoice: (position) => `Rimuovi la scelta ${position}`,

  example: "Esempio: Fatturato",
  typeHelp: "In seguito il tipo non si potrà più cambiare.",
  groupExample:
    "Esempio: delle sedi, con una città e una superficie. Sceglierà i campi subito dopo.",
  repeatable: "Ripetibile in una scheda",
  several: "Più valori possibili",

  addTo: (name) => `Aggiungi: ${name}`,
  addRow: "Aggiungi una riga",
  addValue: "Aggiungi un valore",

  /** Lists of types, such as those of the addresses. */
  deletedType: "Tipo eliminato",
};
export default schemas;
