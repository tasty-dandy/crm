/** What relates two records of any objects, and its types. */
import { plural } from "../words.ts";

export default {
  title: "Beziehungen",
  type: "Beziehungstyp",
  types: "Beziehungstypen",
  typesOf: (module: string) => `Beziehungstypen des Moduls „${module}“`,
  newType: "Neuer Beziehungstyp",
  seeAll: "Alle Typen ansehen",
  none: "Kein Beziehungstyp.",
  intro: "Eine Beziehung verbindet zwei Einträge, desselben Objekts oder nicht: „Vermittelt von“, „Partner von“. Sie lässt sich auch in der Produktion hinzufügen.",
  /** In the production, where the other settings cannot be changed. */
  inProduction: "Objekte, Seiten und Automatisierungen werden in einer Kopie geändert. Die Beziehungstypen werden hier geändert.",
  between: "Zwischen",
  /** In the table of the types. */
  oneWay: "In einer Richtung",
  otherWay: "In der anderen",
  usage: "Verwendet",
  never: "nie",
  used: (count: number) => plural(count, "Mal", "Mal"),
  usedHelp: (times: string) => `${times} verwendet: Er lässt sich archivieren, und seine Objekte ändern sich nicht mehr.`,
  /** Its relations were all removed. */
  usedBefore: "nicht mehr",
  usedBeforeHelp: "Wurde schon verwendet: Er lässt sich archivieren, und seine Objekte ändern sich nicht mehr.",
  neverUsed: "Nie verwendet: Noch lässt sich alles ändern, oder der Typ löschen.",
  archivedType: "Archiviert: Seine Beziehungen bleiben sichtbar, und niemand fügt welche hinzu.",
  archived: "Archiviert",
  deleteType: "Typ löschen",
  one: "Nur eine",
  many: "Mehrere",
  noCondition: "Keine Bedingung",
  /** What « one » or « several » means for these objects. */
  can: (from: string, to: string, several: boolean) =>
    several
      ? `Ein Eintrag „${from}“ kann mit mehreren Einträgen „${to}“ verbunden werden.`
      : `Ein Eintrag „${from}“ ist mit nur einem Eintrag „${to}“ verbunden.`,
  /** On the page of a record. */
  relation: "Beziehung",
  record: "Eintrag",
  middle: "In der Mitte",
  relate: "Mit einem Eintrag verbinden",
  empty: "Keine Beziehung.",
  /** One of the two records no longer meets what the type asks. */
  offGuard: "Außerhalb der Bedingungen",
  offGuardHelp: "„Außerhalb der Bedingungen“: Einer der beiden Einträge erfüllt die Bedingung der Beziehung nicht mehr. Die Beziehung bleibt.",
  which: "Welche Beziehung",
  noneOffered: "Für diesen Eintrag ist keine Beziehung möglich.",
  whichRecord: "Welcher Eintrag",
  search: "Nach Namen suchen",
  noMatch: "Kein Eintrag passt.",
  onlyThose: (guard: string) => `Nur die Einträge, die „${guard}“ erfüllen, werden angeboten.`,
  submit: "Verbinden",
  removing: "Beziehung entfernen?",
  /** Ended by a full stop, then by what its history keeps. */
  noLonger: (relation: string, record: string) => `${relation}: ${record}. Beide Einträge bleiben`,
  middleArchived: (object: string) => `Der zugehörige Eintrag „${object}“ wird archiviert.`,

  /** In the history, after the name of who did it. */
  did: {
    added: (name: string | null) => (name ? `hat eine Beziehung „${name}“ hinzugefügt` : "hat eine Beziehung hinzugefügt"),
    changed: (name: string | null) => (name ? `hat die Beziehung „${name}“ geändert` : "hat eine Beziehung geändert"),
    removed: (name: string | null) => (name ? `hat die Beziehung „${name}“ entfernt` : "hat eine Beziehung entfernt"),
  },
  /** Where a version is put in production. */
  replaces: "Diesen Beziehungstyp gibt es in der Produktion schon: Er wird ersetzt, und seine Beziehungen bleiben.",
};
