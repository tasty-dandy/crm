import type { Texts } from "../index.ts";

const schemas: Texts["schemas"] = {
  toEdit: "Um Eigenschaften zu bearbeiten",
  types: {
    text: "Text",
    number: "Zahl",
    date: "Datum",
    boolean: "Ja oder Nein",
    choice: "Auswahl aus einer Liste",
    object: "Feldgruppe",
  },

  groupDeletedToo: "Die Felder dieser Gruppe werden ebenfalls gelöscht.",

  possibleChoices: "Mögliche Auswahl",
  choice: (position) => `Auswahl ${position}`,
  addChoice: "Auswahl hinzufügen",
  removeChoice: (position) => `Auswahl ${position} entfernen`,

  example: "Beispiel: Umsatz",
  typeHelp: "Der Typ kann später nicht mehr geändert werden.",
  groupExample:
    "Beispiel: Standorte mit Ort und Fläche. Die Felder wählen Sie direkt im Anschluss.",
  repeatable: "In einem Eintrag wiederholbar",
  several: "Mehrere Werte möglich",

  addTo: (name) => `Hinzufügen: ${name}`,
  addRow: "Zeile hinzufügen",
  addValue: "Wert hinzufügen",

  /** Lists of types, such as those of the addresses. */
  deletedType: "Gelöschter Typ",
};
export default schemas;
