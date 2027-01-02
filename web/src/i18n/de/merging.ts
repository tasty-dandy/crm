import { number, plural } from "../words.ts";

export default {
  merge: "Zusammenführen",
  title: (name: string) => `„${name}“ zusammenführen`,
  these: (one: string, other: string) => `„${one}“ und „${other}“ zusammenführen`,
  intro: "Aus beiden Einträgen wird einer. Wählen Sie, welchen Sie behalten, und dann die Werte, die sich unterscheiden.",
  other: "Der andere Eintrag",

  differences: "Was sich unterscheidet",
  field: "Feld",
  kept: "Behaltener Eintrag",
  thisOne: "Dieser",
  keep: (name: string) => `„${name}“ behalten`,
  take: (field: string, value: string) => `${field}: ${value}`,
  noDifference: "Beide Einträge haben dieselben Werte.",
  same: (count: number) =>
    count === 1 ? "1 weiteres Feld ist gleich. Ansehen" : `${number(count)} weitere Felder sind gleich. Ansehen`,

  joins: (kept: string) => `Was zu „${kept}“ kommt`,
  what: "Was",
  count: "Anzahl",
  outcome: "Danach",
  follows: "Kommt zum behaltenen Eintrag.",
  total: (count: number) => `Insgesamt ${number(count)}.`,
  sameOnBoth: (count: number) => `${number(count)} auf beiden Seiten, nur einmal behalten.`,
  stops: (count: number) => plural(count, "endet.", "enden."),

  next: "Weiter",
  back: "Zurück",
  onlyOne: "Nur eine Angabe erlaubt",
  onlyOneHelp: (what: string) => `„${what}“ erlaubt nur eine Angabe, und jeder Eintrag hat seine eigene.`,
  which: "Welche soll bleiben?",
  ofRecord: (name: string) => `Bei „${name}“`,

  sure: (other: string, kept: string) => `„${other}“ in „${kept}“ aufnehmen?`,
  final: "Das lässt sich nicht rückgängig machen.",
  finalHelp: (other: string, kept: string) => `„${other}“ wird archiviert und verweist auf „${kept}“.`,
  some: (what: string, count: number) => `${what} (${number(count)})`,
  leaving: (what: string[]) => `Wechseln den Eintrag: ${what.join(", ")}.`,
  stopping: (what: string[]) => `Enden: ${what.join(", ")}.`,
  failed: "Die Einträge konnten nicht zusammengeführt werden. Nichts hat sich geändert.",
  changed: "Einer der beiden Einträge hat sich geändert, während Sie gewählt haben. Bitte prüfen Sie erneut.",

  merged: "Zusammengeführt",
  into: "Aufgenommen in",
  when: (day: string, by: string | null) => `am ${day}${by ? `, von ${by}` : ""}`,
  onlyRead: "Nur lesbar. Lässt sich nicht wiederherstellen. Die Suche nach der alten Nummer führt zum behaltenen Eintrag.",
  told: "hat diesen Eintrag mit einem anderen zusammengeführt",
  stoppedBy: "Beide zusammengeführten Einträge folgten diesem Workflow.",
};
