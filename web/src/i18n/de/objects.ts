import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const objects: Texts["objects"] = {
  title: "Objekte",
  module: "Modul",
  itsObjects: "Seine Objekte",
  /** Those that the tenant made. */
  ownLists: (tenant) => `Listen von ${tenant}`,
  diagramOf: (object) => `Diagramm des Objekts ${object}`,
  diagramOfList: (list) => `Diagramm der Liste ${list}`,
  tableHelp: "Pfeiltasten nach oben und unten, um die Felder zu durchlaufen.",
  linkHelp: "Eingabetaste, um die Verknüpfung zu sehen.",
  zoomIn: "Vergrößern",
  zoomOut: "Verkleinern",
  zoom: (percent) => `${percent}, zurück zur normalen Größe`,
  fit: "Alles anzeigen",
  focus: "Auf die Auswahl zentrieren",
  gridWidth: "Breite der Eigenschaften",
  hideGrid: "Eigenschaften ausblenden",
  showGrid: "Eigenschaften einblenden",
  hideChoices: "Objektliste ausblenden",
  showChoices: "Objektliste einblenden",
  choose: "Auswählen",

  table: "Tabelle",
  object: "Objekt",
  part: "Verknüpfte Tabelle",
  /** Object or linked table: what the CRM guarantees about a table. */
  standard: "Standard",
  list: "Werteliste",
  link: "Verknüpfung",
  nativeField: "Feld des CRM",
  addedBy: (tenant) => `Von ${tenant} hinzugefügtes Feld`,
  valueOf: (list) => `Wert der Liste ${list}`,

  /** Types of field, in a few letters. */
  kinds: {
    text: "Text",
    number: "Zahl",
    date: "Datum",
    boolean: "Ja oder Nein",
    choice: "Auswahl",
    url: "Link",
    country: "Land",
    value: "Liste",
    group: "Gruppe",
  },

  general: "Allgemein",
  fields: "Felder",
  links: "Verknüpfungen",
  translations: "Übersetzungen",
  entry: "Eingabe",
  rules: "Regeln",
  usage: "Verwendung",
  itsFields: (count) => `Felder der Gruppe (${count})`,
  archivedFields: "Archivierte Felder",
  values: (count) => `Werte (${count})`,
  archivedValues: "Archivierte Werte",

  key: "Schlüssel",
  history: "Verlauf",
  native: "Des CRM",
  added: "Hinzugefügt",
  several: "Mehrere",
  place: "Position",
  first: "An erster Stelle",
  after: (name) => `Nach ${name}`,
  group: "Gruppe",
  filledOn: "Ausgefüllt bei",
  chosenOn: "Gewählt bei",
  somewhere: "Mindestens ein Eintrag",
  nowhere: "Kein Eintrag",
  unused: "Nicht verwendet",
  usedBy: "Verwendet von",
  noUser: "Kein Feld",
  archivedUser: (user) => `${user} (archiviert)`,
  tree: "Hierarchie",
  partOf: "Gehört zu",
  noParent: "Erste Ebene",
  field: "Vom Feld",
  to: "Nach",

  /** The names given here are already in lower case. */
  count: (count, one, several) => plural(count, one, several),
  per: (one) => `Je ${one}`,
  exactlyOne: (one) => `1 ${one}`,
  oneAtMost: (one) => `Höchstens 1 ${one}`,
  many: (several) => `Mehrere ${several}`,
  /** At the ends of a link. */
  one: "1",
  manyShort: "n",
  removal: "Wenn ein Wert entfernt wird",
  whenUsed: "Verwendet",
  isArchived: "Er wird archiviert",
  whenUnused: "Nicht verwendet",
  isDeleted: "Er wird gelöscht",
  open: (name) => `${name} öffnen`,

  addField: "Feld hinzufügen",
  newField: "Neues Feld",
  createField: "Feld anlegen",
  fieldCreated: (name) => `Das Feld „${name}“ wurde angelegt.`,
  fieldDeleted: (name) => `Das Feld „${name}“ wurde gelöscht.`,
  deleteField: "Feld löschen",
  fieldUnused: "Kein Eintrag verwendet es.",
  fieldArchived:
    "Archiviertes Feld: Es erscheint nicht mehr in den Einträgen, seine Werte bleiben aber erhalten.",
  noField: "Noch kein Feld.",

  addValue: "Wert hinzufügen",
  addValueIn: (name) => `In ${name} hinzufügen`,
  newValue: "Neuer Wert",
  valueCreated: (name) => `„${name}“ wurde hinzugefügt. Der Wert kann jetzt in den Einträgen gewählt werden.`,
  valueDeleted: (name) => `Der Wert „${name}“ wurde gelöscht.`,
  deleteValue: "Wert löschen",
  valueUnused: "Nichts verwendet ihn.",
  valueArchived:
    "Archivierter Wert: Er steht nicht mehr zur Auswahl, Einträge, die ihn haben, behalten ihn aber.",
  branchArchived:
    "Archivierter Wert: Er steht nicht mehr zur Auswahl, ebenso wenig, was er enthält. Einträge, die ihn haben, behalten ihn.",
  noValue: "Noch kein Wert.",
  renameHelp: "Der neue Name erscheint überall, wo dieser Wert verwendet wird.",
  moveHelp: "Was er enthält, zieht mit um.",
  keepOne: "Mindestens ein Wert muss bleiben.",

  /** One of a list. */
  oneValue: "Wert",
  newList: "Neue Liste",
  listName: "Name der Liste",
  listExample: "Beispiel: Herkunft des Kontakts",
  treeHelp: "Ein Wert kann zu einem anderen gehören.",
  answers: "Antworten",
  oneAnswer: "Nur eine",
  severalAnswers: "Mehrere",
  answersHelp: "„Mehrere“ erlaubt die Auswahl mehrerer Werte.",
  listCreated: "Das Feld und seine Liste sind angelegt. Fügen Sie jetzt die Werte hinzu.",
  /** Asked when something is created, when the company has another language. */
  englishName: "Name auf Englisch",
  englishHelp: "Daraus wird der Schlüssel gebildet.",
  englishListName: "Name der Liste auf Englisch",
  listKey: "Schlüssel der Liste",
  keyHelp: "Aus dem englischen Namen gebildet. Er ändert sich nicht mehr.",
  topHelp: "„Erste Ebene“ ordnet ihn keinem anderen zu.",
  atEnd: "Am Ende",
  addInCopy: "Fügen Sie den Wert in einer Testumgebung hinzu und übernehmen Sie ihn dann in die Produktion.",
  changeInCopy:
    "Die Einstellungen der Produktion sind gesperrt. Ändern Sie die Liste in einer Testumgebung und übernehmen Sie sie dann in die Produktion.",
  renameListHelp: "Die Einträge ändern sich nicht.",
  listNameTaken: (name) => `„${name}“ gibt es bereits: Wählen Sie einen anderen Namen.`,
  listStays: (fields) =>
    fields === 1
      ? "Die Liste bleibt, solange es dieses Feld gibt, auch archiviert."
      : "Die Liste bleibt, solange es diese Felder gibt, auch archiviert.",
  deleteList: "Liste löschen",
  listUnused: (values) => {
    const lost = values === 1 ? " Ihr Wert wird ebenfalls gelöscht." : ` Ihre ${values} Werte werden ebenfalls gelöscht.`;
    return `Kein Feld verwendet diese Liste.${values > 0 ? lost : ""}`;
  },
  listDeleted: (name) => `Die Liste „${name}“ wurde gelöscht.`,
  /** After its last field is deleted. */
  listKept: (name, tenant) => `Seine Liste „${name}“ bleibt unter „Listen von ${tenant}“.`,
  saved: "Änderungen gespeichert.",
};
export default objects;
