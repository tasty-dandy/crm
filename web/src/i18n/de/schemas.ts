import type { Texts } from "../index.ts";

const schemas: Texts["schemas"] = {
  toEdit: "Um Eigenschaften zu bearbeiten",
  types: {
    text: "Text",
    number: "Zahl",
    date: "Datum",
    boolean: "Ja oder Nein",
    list: "Werteliste",
    link: "Verknüpfung mit einem Objekt",
    object: "Feldgruppe",
  },

  groupDeletedToo: "Die Felder dieser Gruppe werden ebenfalls gelöscht.",

  example: "Beispiel: Umsatz",
  typeHelp: "Der Typ kann später nicht mehr geändert werden.",
  groupExample:
    "Beispiel: Standorte mit Ort und Fläche. Die Felder wählen Sie direkt im Anschluss.",
  repeatable: "In einem Eintrag wiederholbar",
  several: "Mehrere Werte möglich",

  addTo: (name) => `Hinzufügen: ${name}`,
  addRow: "Zeile hinzufügen",
  addValue: "Wert hinzufügen",
  emptyList: "Liste noch leer",

  /** Lists of types, such as those of the addresses. */
  deletedType: "Gelöschter Typ",
};
export default schemas;
