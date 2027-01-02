/** The rules of the company that refuse an action, and going on in spite of them. */
import { enumeration } from "../words.ts";

export default {
  /** Group of the rules in the grid of an object. */
  title: "Regeln „Aktion ablehnen“",
  kind: "Aktion ablehnen",
  add: "Regel hinzufügen",
  create: "Regel hinzufügen",
  created: (name: string) => `Die Regel „${name}“ ist hinzugefügt.`,
  delete: "Regel löschen",
  deleted: (name: string) => `Die Regel „${name}“ ist gelöscht.`,
  deleting: "Die Aktion ist dann wieder erlaubt. Kein Eintrag ändert sich.",
  none: "Keine Regel.",
  /** What a rule does, on its line. */
  when: (action: string, guard: string) => `${action}, abgelehnt wenn „${guard}“`,
  toFix: "Zu korrigieren",
  /** A field or a role that a rule still has. */
  gone: "Inzwischen gelöscht",
  /** The fields that make the rule refuse, and that it also keeps from being changed. */
  stuck: (fields: string[]) =>
    `Wenn ${enumeration(fields.map((one) => `„${one}“`))} die Regel auslöst, kann es niemand mehr korrigieren: Die Regel lehnt auch diese Änderung ab.`,
  broken: (name: string) => `Die Regel „${name}“ kann nicht mehr geprüft werden: Sie muss korrigiert werden. Bis dahin lehnt sie ab.`,

  /** Going on all the same. */
  override: "Regel übergehen …",
  anyway: { create: "Trotzdem anlegen", edit: "Trotzdem ändern", archive: "Trotzdem archivieren", restore: "Trotzdem wiederherstellen", other: "Trotzdem fortfahren" },
  question: (what: string) => `${what}?`,
  rules: (names: string[]) =>
    `${names.length === 1 ? "Regel: " : "Regeln: "}${enumeration(names)}`,
  why: "Grund",
  whyHelp: "Bleibt im Verlauf des Eintrags.",
  once: "Gilt nur für diese Aktion.",
  /** In the history, after the name of who did it. */
  overrode: (rule: string) => `hat die Regel „${rule}“ übergangen`,
};
