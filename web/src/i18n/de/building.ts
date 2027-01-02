/** Building widgets in « Modules », apart from the pages they go on. */
import type { Texts } from "../index.ts";
import { number, plural } from "../words.ts";

const building: Texts["building"] = {
  title: "Widgets",
  itsWidgets: "Seine Widgets",
  create: "Neues Widget",
  toEdit: "Um Widgets zu erstellen",
  intro:
    "Ein Widget zeigt Daten auf einer Seite. Wählen Sie seine Form, sein Objekt und dann, was es zeigt.",
  chooseForm: "Wählen Sie eine Form.",
  example: {
    label: "Beispiel für ein Widget",
    note: "Beispiel mit erfundenen Daten. Das Objekt und was es zeigt, wählen Sie danach.",
    titles: {
      button: "Installation anfordern",
      number: "Neue Geschäfte",
      details: "Auf einen Blick",
      list: "Laufende Geschäfte",
      table: "Geschäfte im Blick",
      bars: "Betrag je Schritt",
      timeline: "Letzte Aktivitäten",
      rail: "Fortschritt",
      step_times: "Zeit je Schritt",
    },
    detail: "in diesem Monat",
    labels: { customer: "Kunde", amount: "Betrag", date: "Geplante Unterschrift", city: "Stadt", step: "Schritt", average: "Im Durchschnitt", longest: "Am längsten" },
    cities: ["Köln", "Bremen", "Leipzig"],
    deals: ["Umbau der Zentrale", "Jahresvertrag", "Ausbau des Standorts"],
    steps: ["Zu prüfen", "Angebot", "Verhandlung", "Unterschrift"],
    events: ["Anruf", "Termin", "Angebot gesendet"],
  },
  previous: "Zurück",
  objectHelp: "Die Seite wählen Sie noch nicht: Dasselbe Widget kann auf mehreren stehen.",
  reachable: (page) => `Nur verknüpfte Objekte sind hier, für: ${page}.`,
  addedBy: (tenant) => `Von ${tenant} hinzugefügtes Widget`,
  previewWith: "Vorschau mit",
  noPreview: "Für die Vorschau braucht man das Recht, Widgets zu erstellen.",
  placed: "Wo es steht",
  nowhere: "Es steht auf keiner Seite.",
  submit: "Widget erstellen",
  created: "Das Widget ist erstellt. Platzieren Sie es mit „Seite anpassen“.",
  createAndReturn: "Erstellen und zurück zur Seite",
  saveAndReturn: "Speichern und zurück zur Seite",
  comeBack: (from) => `Nach dem Erstellen wird dieses Widget in „${from}“ hinzugefügt.`,
  saved: "Änderungen gespeichert.",
  everywhere: (name) => `„${name}“ überall ändern?`,
  allChange: (count) => `Es steht auf ${number(count)} Seiten. Alle ändern sich:`,
  changeAll: (count) => count === 2 ? "Beide Seiten ändern" : `Die ${number(count)} Seiten ändern`,
  changedBy: (name) => `${name ?? "Jemand"} hat dieses Widget gerade geändert`,
  placedOn: "Diese Seiten zeigen es:",
  removeFirst: "Entfernen Sie es zuerst von diesen Seiten.",
  added: (name, section) => `„${name}“ wurde in „${section}“ hinzugefügt.`,
  change: "Ändern, was es zeigt, unter „Module“",

  /** Those of a module of the company, and what a version of it brings. */
  ofModule: (module) => `Widget des Moduls „${module}“`,
  whichHelp: "Ein Widget gehört zum Modul seines Objekts.",
  chooseModule: "Wählen Sie ein Modul.",
  changedHere: "Sie haben dieses Widget geändert.",
  takenBack: "Das Widget entspricht wieder der Version des Moduls.",
  screenOfModule: "Ihre Anordnung wird mit dem Modul geliefert. Das Unternehmen kann sie danach ändern.",
  arriving: "Von den Modulen gelieferte Widgets",
  arrives: (module, count) =>
    `Das Modul „${module}“ kommt mit ${plural(count, "Widget", "Widgets")}.`,
  corrects: (module, count) =>
    `Das Modul „${module}“ korrigiert ${plural(count, "Widget", "Widgets")}.`,
  alreadyPlaced: "Bereits platziert",
  toPlace: "Noch zu platzieren",
  on: (name, pages) => `${name}, auf: ${pages}`,
  toPlaceHelp: "Ein geliefertes Widget platziert sich nie von selbst. Fügen Sie es mit „Seite anpassen“ hinzu.",
};

export default building;
