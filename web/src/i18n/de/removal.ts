import type { Texts } from "../index.ts";

const removal: Texts["removal"] = {
  quoted: (name) => `„${name}“`,
  goesWith: "Was mit gelöscht wird",
  alone: "Sonst wird nichts gelöscht.",
  changes: "Was sich anderswo ändert",
  later:
    "Die Produktion ändert sich noch nicht. Wenn sie Einträge enthält, wählen Sie beim Übernehmen, ob sie archiviert oder endgültig gelöscht werden.",
  archives: "Archiviert",
  notice: "Archiviert. Die Daten bleiben in der Produktion erhalten.",
  noticeHere: "Archiviert. Die Daten bleiben erhalten.",
  lookOnly: "Sie können den Inhalt ansehen. Solange er archiviert ist, wird nichts geändert.",
  archiving: "Archivierung",
  on: "Am",
  by: "Von",
  kept: "Aufbewahrte Daten",
  restore: "Wiederherstellen",
  erase: "Endgültig löschen",
  openFirst:
    "Beginnen Sie zum Wiederherstellen zuerst, die Einstellungen dieser Umgebung zu ändern.",
  elsewhere:
    "Ein Modul wird in einer Testumgebung wiederhergestellt und dann in die Produktion übernommen.",
  withModule: "Das Modul ist archiviert: Stellen Sie es zuerst wieder her.",
  restoring: (name) => `„${name}“ wiederherstellen?`,
  comeBack: (names) => `Das kommt in diese Umgebung zurück, ohne Einträge: ${names}.`,
  inProduction: (held) => `Beim Übernehmen erhält die Produktion zurück: ${held}.`,
  needsToo: (name, needed) =>
    `„${name}“ benötigt ${needed}, ebenfalls archiviert. Alles wird zusammen wiederhergestellt.`,
  restoreAll: (count) => (count === 2 ? "Beide wiederherstellen" : "Alle wiederherstellen"),
  restored: {
    module: "Das Modul ist wiederhergestellt.",
    object: "Das Objekt ist wiederhergestellt.",
    table: "Die Tabelle ist wiederhergestellt.",
  },
  erasing: (name) => `„${name}“ endgültig löschen?`,
  erasingHelp: (held) =>
    `Beim Übernehmen verliert die Produktion: ${held}. Kurz davor wird eine Sicherung erstellt. Der Schlüssel wird wieder frei.`,
  erasingEmpty: "Der Schlüssel wird wieder frei.",
  seeModule: "Archiviertes Modul ansehen",
  seeObject: "Archiviertes Objekt ansehen",
  rowsOf: (table) => `1 Zeile von „${table}“`,
  contains: (held) => `Die Produktion enthält ${held}. Was soll geschehen?`,
  archiveHelp: "Es verschwindet von den Bildschirmen. Die Daten bleiben und können zurückkommen.",
  eraseHelp: "Die Daten werden gelöscht. Kurz davor wird eine Sicherung erstellt.",
  neverErased: "Einige Einträge haben dort Angaben: Sie bleiben erhalten. Sie können sie nur archivieren.",
  alreadyArchived:
    "Es ist bereits archiviert. Um es zu behalten, stellen Sie es in der Testumgebung wieder her oder verwerfen Sie diese Änderung.",
  comesBack: (held) =>
    `Die Produktion erhält zurück: ${held}, mit ihrem Verlauf. Die Rollen erhalten ihre früheren Rechte zurück. Kurz davor wird eine Sicherung erstellt.`,
};
export default removal;
