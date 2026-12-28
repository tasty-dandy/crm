import type { Texts } from "../index.ts";

const schemas: Texts["schemas"] = {
  properties: "Eigenschaften",
  propertiesHelp: (tenant) =>
    `Die Felder, die ${tenant} den Einträgen hinzufügt. Sie erscheinen dort in dieser Reihenfolge.`,
  toEdit: "Um Eigenschaften zu bearbeiten",
  table: "Anzupassende Tabelle",
  alreadyThere: (columns) => `Bereits vorhandene Felder: ${columns}.`,
  types: {
    text: "Text",
    number: "Zahl",
    date: "Datum",
    boolean: "Ja oder Nein",
    choice: "Auswahl aus einer Liste",
    object: "Feldgruppe",
  },
  choices: (names) => `Auswahl: ${names}`,
  group: (fields) => `Gruppe: ${fields}`,
  repeatedGroup: (fields) => `Wiederholbare Gruppe: ${fields}`,
  noField: "kein Feld",
  severalValues: (type) => `${type} (mehrere Werte)`,
  andRequired: ", Pflichtfeld",

  none: "Noch keine Eigenschaft",
  noneHelp: "Fügen Sie die erste hinzu: Name und Typ genügen.",
  actions: "Aktionen",
  fieldsOf: (name) => `Felder von ${name}`,
  chooseFields: "Felder wählen",
  archived: "Archivierte Eigenschaften",
  archivedHelp: "Sie erscheinen nicht mehr in den Einträgen. Ihre Werte bleiben erhalten.",
  unused: "Kein Eintrag verwendet sie.",
  groupDeletedToo: "Die Felder dieser Gruppe werden ebenfalls gelöscht.",
  deleteProperty: "Eigenschaft löschen",
  typeIsFixed: (type) => `Typ: ${type}. Er kann nicht mehr geändert werden.`,

  possibleChoices: "Mögliche Auswahl",
  choice: (position) => `Auswahl ${position}`,
  addChoice: "Auswahl hinzufügen",
  removeChoice: (position) => `Auswahl ${position} entfernen`,

  add: "Neue Eigenschaft",
  addThis: "Eigenschaft hinzufügen",
  example: "Beispiel: Umsatz",
  typeHelp: "Der Typ kann später nicht mehr geändert werden.",
  groupExample:
    "Beispiel: Standorte mit Ort und Fläche. Die Felder wählen Sie direkt im Anschluss.",
  repeatable: "In einem Eintrag wiederholbar",
  several: "Mehrere Werte möglich",
  groupHelp: "Die Felder dieser Gruppe.",
  repeatedGroupHelp:
    "Die Felder dieser Gruppe, auszufüllen für jede Zeile, die einem Eintrag hinzugefügt wird.",

  addTo: (name) => `Hinzufügen: ${name}`,
  addRow: "Zeile hinzufügen",
  addValue: "Wert hinzufügen",

  /** Lists of types, such as those of the addresses. */
  keepOneType: "Mindestens ein Typ muss bleiben.",
  archivedTypes: "Archivierte Typen",
  archivedTypesHelp: "Einträge, die sie verwenden, behalten sie.",
  newType: "Neuer Typ",
  addType: "Typ hinzufügen",
  typeNameHelp: "Der neue Name erscheint überall, wo dieser Typ verwendet wird.",
  unusedType: "Nichts verwendet ihn.",
  deleteType: "Typ löschen",
  deletedType: "Gelöschter Typ",
};
export default schemas;
