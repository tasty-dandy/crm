/** Arranging a screen and its widgets. */
import type { Texts } from "../index.ts";
import { number, plural } from "../words.ts";

const arrange: Texts["arrange"] = {
  customize: "Seite anpassen",
  arranging: (screen) => `Sie passen an: ${screen}.`,
  forEveryone: "Das ganze Unternehmen sieht sie dann so.",
  toArrange: "Um Seiten anzupassen",
  unknown: "Diesen Bildschirm gibt es nicht",

  seenWith: "Ansehen mit",
  otherRecord: "Ein anderer Eintrag…",
  findRecord: "Eintrag suchen",
  noRecordMatch: "Kein Eintrag passt.",
  noRecord: "Noch kein Eintrag zum Anzeigen: Die Widgets bleiben leer.",
  fixed: "Der obere Teil der Seite ist fest.",

  reset: "Zurück zur ursprünglichen Seite",
  resetTitle: "Zur ursprünglichen Seite zurückkehren?",
  resetHelp:
    "Die Seite bekommt sofort ihre ursprüngliche Anordnung zurück, für das ganze Unternehmen. Kein Widget wird gelöscht: Sie bleiben im Menü „+“.",
  resetDone: "Die Seite hat wieder ihre ursprüngliche Anordnung.",

  leavingLoses: "Ihre Änderungen an der Seite gehen verloren.",
  keepArranging: "Weiter anpassen",
  leave: "Verlassen",
  changedBy: (name) => `${name ?? "Jemand"} hat diese Seite gerade geändert`,
  changedHelp:
    "Nichts wird überschrieben. Laden Sie neu, um diese Version zu sehen: Ihre Änderungen müssen Sie dann wiederholen.",
  seeTheirs: "Diese Version ansehen",
  stay: "Hier bleiben",
  quoted: (name) => `„${name}“`,
  toFix: "Eine Einstellung fehlt oder passt nicht.",

  /** About the page itself, and where it cannot be composed. */
  ofBase: "Seite des Basismoduls",
  startsFrom: "Geht aus von",
  suppliedBy: "Bereitgestellt von",
  byCrm: "Dem CRM: Sie lässt sich gestalten, aber nicht löschen",
  sameForAll: "Das ganze Unternehmen sieht dieselbe Anordnung.",
  layout: "Anordnung",
  asItCame: "Das ist die ursprüngliche Seite.",
  noLongerAsItCame: "Das ist nicht mehr die ursprüngliche Seite.",
  changedByLabel: "Geändert von",
  changedAt: "Geändert am",
  arranged: "geändert",
  elsewhere: "Die Seite eines Eintrags wird in einer Testumgebung gestaltet und dann in die Produktion übernommen.",
  notOpen: "Um die Seite eines Eintrags zu gestalten, beginnen Sie zuerst, die Einstellungen dieser Umgebung zu ändern.",
  createFirst: "Legen Sie einen ersten Eintrag an, um die Seite mit echten Daten zu sehen.",
  /** `names`: « Opportunités ». */
  seenByRoles: (names) => `Die Rollen, die Folgendes sehen dürfen: ${names}.`,

  section: "Abschnitt",
  unnamed: "Abschnitt ohne Namen",
  name: "Name",
  nameHelp: "Er steht über dem Bereich. Ohne Namen ist nichts zu sehen.",
  arrangement: "Anordnung",
  content: "Inhalt",
  arrangements: { left: "Von links", top: "Von oben", tabs: "In Reitern" },
  width: "Breite",
  widths: { full: "Ganze Breite", two_thirds: "Zwei Drittel", half: "Hälfte", third: "Ein Drittel" },
  size: "Größe",
  sizes: { small: "Klein", medium: "Mittel", large: "Groß" },
  position: "Platz",
  within: "In",
  directly: "Direkt auf der Seite",
  emptySection: "Leerer Abschnitt: Er ist auf der Seite nicht zu sehen.",
  emptyTab: "Leerer Reiter: Er ist auf der Seite nicht zu sehen.",
  nothingToShow: "Zurzeit leer: Dieser Block ist auf diesem Datensatz nicht zu sehen.",
  nothingHere: "Noch nichts.",
  addSection: "Abschnitt hinzufügen",
  addWidget: "Widget hinzufügen",
  tab: "Reiter",
  newTab: "Neuer Reiter",
  firstTab: "Reiter 1",
  tooDeep: "Es gäbe zu viele Ebenen von Abschnitten.",
  leaveTabs: "Nicht mehr in Reitern anordnen?",
  leaveTabsHelp:
    "Die Inhalte der Reiter folgen aufeinander, in ihrer Reihenfolge. Nur ihre Namen verschwinden.",
  leaveTabsConfirm: "Aneinanderreihen",

  up: "Nach oben",
  down: "Nach unten",
  before: "Davor",
  after: "Danach",
  /** Of a widget that leaves the page. */
  staysOffered: "Es bleibt im Menü „+“ verfügbar.",
  moveThis: (name) => `„${name}“ verschieben`,
  setThis: (name) => `„${name}“ einstellen`,
  moveHelp: "Pfeiltasten zum Verschieben, oder ziehen.",
  moved: (name, place, count, within) =>
    `„${name}“: Platz ${number(place)} von ${number(count)}, in „${within}“.`,
  movedOnScreen: (name, place, count) =>
    `„${name}“: Platz ${number(place)} von ${number(count)} auf der Seite.`,
  noFurther: "Weiter geht es nicht.",
  rename: "Umbenennen",
  dragHelp: "Zum Verschieben ziehen",
  renameHelp: "Doppelklick zum Umbenennen",
  widthOf: (name) => `Breite von „${name}“`,
  addInside: (name) => `Zu „${name}“ hinzufügen`,
  undone: "Letzte Änderung rückgängig gemacht.",
  redone: "Änderung wiederhergestellt.",
  nothingToUndo: "Nichts rückgängig zu machen.",
  nothingToRedo: "Nichts wiederherzustellen.",
  removing: (name) => `„${name}“ löschen?`,
  removingHelp: (names, count) =>
    count > 1
      ? `${names} verschwinden von dieser Seite. Sie bleiben im Menü „+“.`
      : `${names} verschwindet von dieser Seite. Es bleibt im Menü „+“.`,
  removeSection: "Abschnitt löschen",
  removeTab: "Reiter löschen",

  addTo: (section) => `In „${section}“`,
  noneSet: "Noch kein Widget passt hierher.",
  refused: "Passen nicht auf diese Seite",
  /** Under each of them: what keeps it away, and what to do. */
  refusals: {
    hidden: "Sie haben keinen Zugriff auf seine Einträge.",
    object: (module, home) =>
      `Es zeigt Einträge des Moduls „${module}“. Um es hinzuzufügen, kreuzen Sie dieses Modul unter „Benötigt“ in „${home}“ an.`,
    form: (module, home) =>
      `Seine Form kommt aus dem Modul „${module}“. Um es hinzuzufügen, kreuzen Sie dieses Modul unter „Benötigt“ in „${home}“ an.`,
    apart: (object) => `Kein ausreichend kurzer Weg führt von diesem Eintrag zu: ${object}.`,
    single:
      "Es zeigt einen einzigen Eintrag, und von hier aus sind mehrere erreichbar. Ändern Sie seine Form, zum Beispiel in „Liste“.",
  },
  next: "Weiter",
  addHere: "Zur Seite hinzufügen",
  deleteWidget: "Widget löschen",

  data: "Daten",
  relatedObjects: "Verknüpfte Objekte",
  filter: "Filtern",
  noObject: "Kein verknüpftes Objekt passt.",
  ways: (count) => plural(count, "Weg", "Wege"),
  thisRecord: "dieser Eintrag",
  single: "nur einer",
  several: "mehrere",
  path: "Weg",
  found: (name, count, record) => `${name}: ${number(count)}, für ${record}`,
  foundInAll: (name, count) => `${name}: ${number(count)}`,
  chooseObject: "Wählen Sie ein Objekt.",
  singleOnly:
    "Diese Form zeigt einen einzigen Eintrag: Nur Beziehungen zu einem einzigen Eintrag sind hier.",
  changeObject: "Objekt wechseln?",
  changeObjectHelp: "Was das Widget zeigt und sein Guard müssen neu gewählt werden.",
  changeObjectConfirm: "Objekt wechseln",

  form: "Form",
  what: "Was gezeigt wird",
  onlyIf: "Nur wenn",
  all: "Alle",
  met: (count, total) => `${number(count)} von ${number(total)}.`,
  sort: "Reihenfolge",
  usualOrder: "Übliche Reihenfolge",
  orders: {
    text: ["A bis Z", "Z bis A"],
    number: ["aufsteigend", "absteigend"],
    date: ["älteste zuerst", "neueste zuerst"],
    boolean: ["nein zuerst", "ja zuerst"],
    listed: ["wie in der Liste", "umgekehrt wie in der Liste"],
  },
  limit: "Höchstens",
  onClick: "Beim Klicken",
  openRecord: "Eintrag öffnen",
  nothing: "Nichts",
  adds: "Schaltfläche zum Hinzufügen",
  information: "Informationen",
  count: "Anzahl der Einträge",
  sum: (name) => `Summe: ${name}`,
  average: (name) => `Durchschnitt: ${name}`,
  addInformation: "Information hinzufügen",
  upThis: (name) => `${name} nach oben`,
  downThis: (name) => `${name} nach unten`,

  steps: "Schritte",
  valuesOf: (name) => `Die Werte von „${name}“`,
  step: (place) => `Schritt ${number(place)}`,
  doneIf: "Erledigt, wenn",
  opensTab: "Öffnet den Reiter",
  noTab: "Keinen",
  addStep: "Schritt hinzufügen",
  inOrder: "Der Reihe nach",

  whenShown: "Wann es gezeigt wird",
  ifRecord: "Wenn der Eintrag",
  always: "Immer",
  whenEmpty: "Wenn es leer ist",
  hideIt: "Ausblenden",
  showIt: "Anzeigen",
  supplied: "Vom CRM bereitgestellt",
  suppliedNameHelp: "Ohne Namen behält es seinen eigenen.",
  fields: "Felder",
  fieldsHelp:
    "„Alle“ zeigt auch später hinzugefügte Felder. Diese Auswahl gilt nur für diese Seite.",
  whichFields: "Zeigen",
  fieldChoices: { all: "Alle", chosen: "Eine Auswahl" },
  chosenFields: "In dieser Reihenfolge",
  addField: "Feld hinzufügen",
  /** Of a widget that other pages have too. */
  alsoOn: (pages) =>
    `Es wird auch anderswo verwendet: ${pages}. Eine Änderung seines Inhalts gilt überall.`,
  saveFirst: "Speichern Sie, um seine Einstellungen unter „Module“ zu öffnen.",
  notSet: "Es fehlen noch Einstellungen.",
  titleNeeded: "Wählen Sie, was als Titel jeder Zeile dient.",
  problems: {
    title: "Geben Sie einen Titel an.",
    event: "Wählen Sie das Ereignis.",
    place: "Wählen Sie, was hier steht.",
    steps: "Es braucht mindestens 2 Schritte.",
    step: "Wählen Sie den Guard dieses Schritts.",
    text: "Schreiben Sie diesen Text.",
  },

  hiddenObject: "Sie sehen diese Einträge nicht: Dieses Widget wird Ihnen nicht gezeigt.",
  goneWidget: "Dieses Widget gibt es nicht mehr. Entfernen Sie es.",
  pick: "Wählen Sie einen Abschnitt, einen Reiter oder ein Widget, um es einzustellen.",

  /** In the journal. */
  notThere: (names) => `Entfernt: ${names}`,
};

export default arrange;
