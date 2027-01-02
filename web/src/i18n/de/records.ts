import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const records: Texts["records"] = {
  record: "Der Eintrag",
  information: "Informationen",
  propertiesOf: (tenant) => `Eigenschaften von ${tenant}`,
  fieldsOf: (tenant) => `Felder von ${tenant}`,
  noProperties: "Noch keine.",
  seeProperties: "Eigenschaften ansehen",
  saveRecord: "Eintrag speichern",

  /** The person in charge. */
  noOwner: "Niemand verantwortlich",
  accessClosed: (name) => `${name} (Zugang gesperrt)`,
  allOwners: "Alle Verantwortlichen",
  youByDefault: "Standardmäßig Sie.",

  /** Filters about the workflow of the records. */
  measured: {
    any: (what) => `${what}: egal`,
    not: (what) => `${what}: nein`,
    tooLong: "Zu lange",
  },
  sort: "Sortieren",
  clearFilters: "Filter löschen",
  export: {
    title: (name) => `„${name}“ exportieren`,
    personal: (count) =>
      `${plural(count, "Spalte ist mit „DSGVO“ gekennzeichnet", "Spalten sind mit „DSGVO“ gekennzeichnet")}. Nach dem Export gelten Ihre Berechtigungen für die Datei nicht mehr.`,
    keep: (name) => `„${name}“ behalten`,
    download: "Herunterladen",
    making: "Wird vorbereitet…",
    tooManyHelp: "Fügen Sie einen Filter hinzu, oder bitten Sie um einen API-Schlüssel, um die Daten zu lesen.",
  },
  pages: "Seiten",
  page: (page, pages) => `Seite ${page} von ${pages}`,
  previous: "Zurück",
  next: "Weiter",
  refineSearch: "Verfeinern Sie die Suche, um die übrigen zu sehen.",

  asItWas: "Der Eintrag im damaligen Stand",
  backToToday: "Zurück zu heute",
  outOfList: "Dieser Eintrag erscheint nicht mehr in der Liste.",
  archiveLocked: "Archivieren eingeschränkt.",
  toArchive: "Um zu archivieren oder wiederherzustellen",

  history: "Verlauf",
  seeAtThatTime: "Eintrag zu diesem Zeitpunkt ansehen",
  /** The history of a record, with that of those that it comes from. */
  sources: {
    of: "Zu",
    here: "Dieser Eintrag",
    all: "Alles",
    only: "Nur dieser Eintrag",
    which: "Welcher Verlauf gezeigt wird",
    /** On a record that others come from: what they are follows. */
    gave: "Daraus entstanden",
  },
  seeOlder: "Ältere Änderungen ansehen",
  created: "hat den Eintrag angelegt",
  archived: "hat den Eintrag archiviert",
  restored: "hat den Eintrag wiederhergestellt",
  anonymised: "hat den Eintrag anonymisiert",
  kept: "hat den Eintrag länger behalten",
  updated: "hat den Eintrag bearbeitet",
  otherChange: "hat eine Änderung vorgenommen",
  byUpdate: "Ein Update des CRM",
  bySupport: "Der CRM-Support",
  through: (name, connection) => `${name}, über ${connection}`,
  bySystem: "Das System",
  following: (person) => `Nach einer Aktion von ${person}`,
  broughtBy: (name) => `Aus dem Import „${name}“`,
  empty: "leer",
  fieldChanged: "geändert",
  contentChanged: "Inhalt geändert",
  deletedProperty: "Eine inzwischen gelöschte Eigenschaft",

  changedMeanwhile: "Dieser Eintrag hat sich während Ihrer Eingabe geändert",
  changedBy: (people, several) =>
    `${people} ${several ? "haben" : "hat"} diesen Eintrag während Ihrer Eingabe bearbeitet`,
  changedByYouToo: "(auch von Ihnen geändert: Ihre Eingabe bleibt erhalten)",
  nothingSaved: "Ihre Eingabe bleibt erhalten, noch ist nichts gespeichert.",
  mergeOne: "Änderung übernehmen und meine Eingabe behalten",
  mergeSeveral: "Änderungen übernehmen und meine Eingabe behalten",
  mergeFirst: "Übernehmen Sie zuerst die oben auf der Seite genannten Änderungen.",

  items: (count) => plural(count, "Element", "Elemente"),
  /** What a single row of each record has: the billing address. */
  useFor: (field) => `Verwenden für: ${field}`,
  useThisFor: (row, field) => `${row}: verwenden für ${field}`,
  goesTo: (field) => `„${field}“ geht an`,
  onlyOne: "Nur eine Zeile pro Eintrag: Hat es eine andere, verliert sie es.",
  alwaysOne: "Um es zu entfernen, kreuzen Sie eine andere Zeile an.",

  staysInHistory: "Sie bleibt im Verlauf sichtbar.",

  toChange: "Zu ändern",
  stillToChange: "zu ändern",
  notOffered: "Dieser Wert steht nicht mehr zur Auswahl.",
  noLongerOffered: (names, count) =>
    `${names} ${count === 1 ? "steht" : "stehen"} nicht mehr zur Auswahl.`,
  quoted: (name) => `„${name}“`,
  fieldRemoved: (name) => `Das Feld „${name}“ wurde gerade entfernt. Ihr Eintrag ist nicht gespeichert.`,
  chooseAnother: "Anderen Wert wählen",
  chooseAnotherFor: (name) => `Anderen Wert wählen: ${name}`,
  mayStillSave: (fields, count) =>
    `Sie können speichern. ${fields} ${count === 1 ? "ist" : "sind"} noch zu ändern.`,
};
export default records;
