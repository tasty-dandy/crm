import type { Texts } from "../index.ts";

const common: Texts["common"] = {
  colon: ": ",
  optional: "(optional)",
  name: "Name",
  type: "Typ",
  required: "Pflichtfeld",
  yes: "Ja",
  no: "Nein",
  notFilled: "Nicht angegeben",
  administrator: "Administrator",
  member: "Mitglied",

  save: "Speichern",
  cancel: "Abbrechen",
  close: "Schließen",
  edit: "Bearbeiten",
  change: "Ändern",
  delete: "Löschen",
  remove: "Entfernen",
  add: "Hinzufügen",
  archive: "Archivieren",
  restore: "Wiederherstellen",
  retry: "Erneut versuchen",

  editThis: (name) => `${name} bearbeiten`,
  deleteThis: (name) => `${name} löschen`,
  removeThis: (name) => `${name} entfernen`,
  archiveThis: (name) => `${name} archivieren`,
  restoreThis: (name) => `${name} wiederherstellen`,
  moveUp: (name) => `${name} nach oben`,
  moveDown: (name) => `${name} nach unten`,
  editing: (name) => `„${name}“ bearbeiten`,
  deleting: (name) => `„${name}“ löschen?`,
  noWayBack: "Das lässt sich nicht rückgängig machen.",

  inLanguage: (label, language) => `${label} (${language})`,
  untranslated: (language) => `Ohne Übersetzung wird der Name auf ${language} angezeigt.`,

  loading: "Wird geladen…",
  notShown: "Diese Seite kann nicht angezeigt werden",
  unexpected: "Ein unerwartetes Problem ist aufgetreten.",
  show: "Anzeigen",
  hide: "Verbergen",
  showTyping: "Eingabe anzeigen",
  hideTyping: "Eingabe verbergen",

  leaving: "Ohne Speichern verlassen?",
  leavingLoses: "Ihre Änderungen gehen verloren.",
  keepTyping: "Weiter bearbeiten",
  leave: "Ohne Speichern verlassen",

  readOnly: "Nur Lesezugriff.",
  askAccess: (purpose, tenant) =>
    `${purpose}, bitten Sie einen Administrator von ${tenant} um Zugriff.`,

  justNow: "Gerade eben",
  today: "Heute",
  yesterday: "Gestern",
};
export default common;
