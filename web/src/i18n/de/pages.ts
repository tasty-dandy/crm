/** The pages that a company makes in its modules, from no record. */
import type { Texts } from "../index.ts";
import arrange from "./arrange.ts";

const pages: Texts["pages"] = {
  title: "Seiten",
  add: "Neue Seite",
  /** Beside those that the CRM supplies. */
  create: "Seite erstellen",
  created: "Die Seite ist erstellt. Fügen Sie einen Abschnitt hinzu, dann Widgets.",
  intro: "Eine Seite fasst Widgets zusammen. Danach gestalten Sie sie und wählen aus, wer sie sieht.",
  atFirst: "Zuerst sieht sie nur der Administrator.",
  inModule: (module) => `Modul „${module}“`,
  of: (module) => `Seite des Moduls „${module}“`,
  titled: (name) => `Seite „${name}“`,
  see: "Seite ansehen",
  compose: "Seite gestalten",
  menu: "Menü links",
  inMenu: "Dort anzeigen",
  follows: "Platziert nach",
  last: "Am Ende",
  kinds: {
    widgets: "Widgets",
    list: "Eine Liste von Einträgen",
    title: "Nichts: ein Titel im Menü",
  },
  /** The page of the records of an object. */
  ofRecord: (name) => `Eintrag „${name}“`,
  titleShort: "Titel",
  addTitle: "Neuer Menütitel",
  createTitle: "Titel erstellen",
  list: "Liste",
  listDetail: "Suche, Sortierung, Filter und neuer Eintrag",
  listOf: (records) => `Die Liste „${records}“`,
  listHelp:
    "Einträge lassen sich dort suchen, sortieren, filtern und erstellen. Jeder sieht nur die, auf die er Zugriff hat.",
  /** What a list on a page shows of each record. */
  columns: "Spalten",
  columnsHelp:
    "„Name“ bleibt an erster Stelle: Er öffnet den Eintrag. „Alle“ zeigt auch später hinzugefügte Felder. Diese Auswahl gilt nur für diese Seite.",
  whichColumns: "Anzeigen",
  columnChoices: { all: "Alle", chosen: "Eine Auswahl" },
  afterName: "Nach „Name“",
  addColumn: "Spalte hinzufügen",
  titleHelp: "Ein Titel fasst im Menü andere Seiten unter sich zusammen. Er lässt sich nicht öffnen.",
  titleOf: (module) => `Menütitel, Modul „${module}“`,
  createdTitle:
    "Der Titel ist erstellt. Um eine Seite darunter zu setzen, öffnen Sie sie und wählen Sie „Platziert unter“.",
  under: "Platziert unter",
  underHelp: "Ein Menüeintrag oder ein Titel. Ein Titel wird über „Neue Seite“ erstellt.",
  firstLevel: "Nichts: auf der ersten Ebene",
  holds: "Andere Seiten stehen unter dieser: Sie bleibt auf der ersten Ebene.",
  back: "Zurück",
  link: "Link",
  linkTo: "Link zu einer Seite",
  linkedTo: (page) => `Link zu „${page}“`,
  target: "Geöffnete Seite",
  chooseTarget: "Wählen Sie eine Seite.",
  linkText: "Text des Links",
  linkTextHelp: "Leer: der Name der Seite.",
  goneTarget: "Diese Seite gibt es nicht mehr.",
  deleteTitle: "Titel löschen",
  titleGoes: "Die Seiten darunter kehren auf die erste Ebene des Menüs zurück.",
  seenBy: "Wer sie sieht",
  seenByHelp: "Jeder sieht dort nur die Einträge, auf die er Zugriff hat.",
  administrator: "Er sieht alle Seiten.",
  member: "Diese Rolle ändert sich nie.",
  which: "Welche",
  everyRecord: "Alle: Diese Seite geht nicht von einem Eintrag aus.",
  empty: "Diese Seite ist leer.",
  nothingForYou: "Sie haben auf keine der Daten dieser Seite Zugriff.",
  elsewhere:
    "Eine Seite wird in einer Testumgebung gestaltet und dann mit ihrem Modul in die Produktion übernommen.",
  notOpened: "Ihre Rolle gibt keinen Zugriff auf diese Seite.",
  delete: "Seite löschen",
  deleted: (name) => `Die Seite „${name}“ ist gelöscht.`,
  deleteInMenu: (roles, count) =>
    count > 1
      ? `Sie verschwindet aus dem Menü der Rollen ${roles}.`
      : `Sie verschwindet aus dem Menü der Rolle ${roles}.`,
  deleteHidden: (roles, count) =>
    count > 1 ? `Die Rollen ${roles} sehen sie nicht mehr.` : `Die Rolle ${roles} sieht sie nicht mehr.`,
  widgetsStay: "Ihre Widgets bleiben im Modul.",
  createAndReturn: "Erstellen und zurück zur Seite",
  saveAndReturn: "Speichern und zurück zur Seite",

  arrange: {
    leavingLoses: arrange.leavingLoses,
    changedBy: arrange.changedBy,
    nameHelp: arrange.nameHelp,
    directly: arrange.directly,
    emptySection: arrange.emptySection,
    emptyTab: arrange.emptyTab,
    movedOnScreen: arrange.movedOnScreen,
    removingHelp: arrange.removingHelp,
    noneSet:
      "Noch kein Widget passt hierher. Angeboten werden nur die dieses Moduls und der unter „Benötigt“ angekreuzten Module.",
    refused: "Passen nicht auf diese Seite",
    refusals: {
      ...arrange.refusals,
      single:
        "Es zeigt einen einzigen Eintrag, und diese Seite zeigt alle. Ändern Sie seine Form, zum Beispiel in „Liste“, oder platzieren Sie es auf der Seite des Eintrags.",
    },
    addHere: arrange.addHere,
  },
};
export default pages;
