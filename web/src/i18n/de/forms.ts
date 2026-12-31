/** The forms that a tenant writes in a module, in TypeScript. */
import type { Texts } from "../index.ts";
import { enumeration, number } from "../words.ts";

const forms: Texts["forms"] = {
  itsForms: "Seine Formen, mit Code",
  none: "Keine Form.",
  create: "Neue Form",
  kind: (module) =>
    `Form des Moduls „${module}“`,
  toEdit: "Um Formen zu schreiben",
  intro: "Eine Form zeichnet ein Widget mit eigenem Code, in einem getrennten Rahmen.",
  code: (name) =>
    `Code von ${name}`,
  files: "Dateien",
  drop: "Datei hinzufügen",
  dropHelp: "Eine anderswo geschriebene .ts-, .js- oder .mjs-Datei. Eine Bibliothek kommt daneben: Nichts kommt aus dem Internet.",
  notCode: (names) =>
    `Keine .ts-, .js- oder .mjs-Datei: ${names}.`,
  replace: (name) =>
    `Code von „${name}“ ersetzen?`,
  replaceHelp: "Es gibt schon Code. Wird er ersetzt, geht nicht Gespeichertes verloren.",
  replaceConfirm: "Code ersetzen",
  beside: (name) =>
    `„${name}“ daneben hinzufügen`,
  besideHelp: (name) =>
    `Daneben verwendet der Code sie mit import … from "./${name}".`,
  line: (line, text) =>
    `Zeile ${number(line)}: ${text}`,
  preview: "Vorschau mit echten Daten der Testumgebung",
  previewObject: "Gezeigte Einträge",
  toFill: "Ein Pflichtplatz hat bei diesem Objekt nichts zu zeigen: Wählen Sie ein anderes.",
  changeCode:
    "Wer den Code ändert, erstellt eine neue Version des Moduls, in einer Testumgebung.",
  places: "Ihre Plätze",
  place: (name) =>
    `Platz „${name}“`,
  newPlace: "Neuer Platz",
  addPlace: "Platz hinzufügen",
  placeKey: "Name im Code",
  placeType: "Erhält",
  types: {
    text: "Text",
    number: "Zahl",
    date: "Datum",
    boolean: "Ja oder Nein",
  },
  required: "Pflicht",
  removePlace: "Diesen Platz entfernen",
  rights: "Was sie tun darf",
  rightNames: {
    open: "Einen Eintrag öffnen",
    create: "Einen Eintrag erstellen",
    position: "Den Standort des Geräts lesen",
  },
  never: "Immer verboten: ins Internet gehen, den Rest der Seite lesen, Ihre Anmeldung verwenden.",
  submit: "Form erstellen",
  created: "Die Form ist erstellt. Sie steht in der Liste „Form“ der Widgets.",
  saved: "Änderungen gespeichert.",
  toFix: "Korrigieren Sie, was rot ist.",
  delete: "Form löschen",
  unused: "Kein Widget verwendet sie.",
  concerned: "Widgets sind betroffen",
  concernedHelp: "Was sie an einem entfernten oder geänderten Platz zeigten, verschwindet. Ein neuer Pflichtplatz ist noch zu füllen.",
  saveAnyway: "Trotzdem speichern",
  changedBy: (name) =>
    `${name ?? "Jemand"} hat diese Form gerade geändert`,
  stuck: "Dieses Widget antwortet nicht mehr.",
  failed: "In diesem Widget ist ein Fehler aufgetreten.",
  unknownPlace: (place, places) =>
    `Den Platz „${place}“ gibt es nicht. ${places.length > 1 ? "Die Plätze sind" : "Der Platz ist"} ${enumeration(places.map((one) => `„${one}“`))}.`,
  drawsNothing: "Der Code gibt „widget“ keine Zeichnung.",
  refused: (action) =>
    `Aktion abgelehnt: ${action}. Haken Sie sie unter „Was sie tun darf“ an, wenn die Form sie braucht.`,
  allowed: (action) =>
    `Aktion erlaubt: ${action}. Die Vorschau bleibt auf dieser Seite.`,
  noPosition: "Der Standort des Geräts ist nicht verfügbar.",
  contains: (module) =>
    `Das Modul „${module}“ enthält Code.`,
  containsHelp: "Er läuft in Produktion nur, wenn Sie ihn annehmen, und solange ihn niemand ändert.",
  can: "Sie darf:",
  canNothing: "Sie zeigt nur ihre Daten.",
  seeCode: "Code ansehen",
  seeChanges: "Änderungen ansehen",
  hideCode: "Code ausblenden",
  asksMore: (actions) =>
    `Neu: Sie will außerdem ${actions}.`,
  accept: "Ich nehme diesen Code an und was er tun darf",
  toAccept: "Nehmen Sie jeden Code an, bevor er in Produktion geht.",
  unchangedLines: (count) =>
    `${count} unveränderte Zeilen`,
  removed: (name) =>
    `Datei entfernt: ${name}`,
};

export default forms;
