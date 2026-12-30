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

  sort: "Sortieren",
  clearFilters: "Filter löschen",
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
  seeOlder: "Ältere Änderungen ansehen",
  created: "hat den Eintrag angelegt",
  archived: "hat den Eintrag archiviert",
  restored: "hat den Eintrag wiederhergestellt",
  updated: "hat den Eintrag bearbeitet",
  otherChange: "hat eine Änderung vorgenommen",
  byUpdate: "Ein Update des CRM",
  bySupport: "Der CRM-Support",
  bySystem: "Das System",
  following: (person) => `Nach einer Aktion von ${person}`,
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
  staysInHistory: "Sie bleibt im Verlauf sichtbar.",
};
export default records;
