/** Changing a view that connections read: whoever does it is told first. */
import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const readers: Texts["readers"] = {
  title: "Verbindungen lesen, was Sie ändern",
  removeColumn: (column) => `Spalte „${column}“ entfernen?`,
  read: (count, view) =>
    `${plural(count, "Verbindung dieser Umgebung hat", "Verbindungen dieser Umgebung haben")} die Ansicht „${view}“ in den letzten 30 Tagen gelesen.`,
  without: (connections, columns) => {
    const they = connections === 1 ? "Sie erhält" : "Sie erhalten";
    return columns.length === 1
      ? `${they} diese Spalte nicht mehr.`
      : `${they} diese Spalten nicht mehr: ${columns.join(", ")}.`;
  },
  gone: (connections) =>
    connections === 1 ? "Sie hat dann keinen Zugriff mehr darauf." : "Sie haben dann keinen Zugriff mehr darauf.",
  onlyCount: "Nur ihre Anzahl wird gezeigt: weder ihre Namen noch ihre Inhaber.",
  connection: "Verbindung",
  lastRead: "Zuletzt gelesen",
  saveAnyway: "Trotzdem speichern",
  losses: {
    column: (name) => `Spalte „${name}“ entfernt`,
    menu: "Die Seite verlässt das Menü",
    list: "Die Liste verlässt die Seite",
    page: "Die Seite wird gelöscht",
    object: (name) => `Das Objekt „${name}“ wird entfernt`,
    module: (name) => `Das Modul „${name}“ wird entfernt`,
  },
  broken: "Verbindungen lesen Ansichten, die sich ändern.",
  brokenHelp:
    "Sie erhalten nicht mehr, was entfernt wird. Informieren Sie ihre Inhaber, bevor Sie dies anwenden.",
  view: "Ansicht",
  whatChanges: "Was sich ändert",
  readBy: "In den letzten 30 Tagen gelesen von",
  by: (count, names) =>
    names ? `${plural(count, "Verbindung", "Verbindungen")}: ${names}` : plural(count, "Verbindung", "Verbindungen"),
  applyAnyway: "Trotzdem anwenden",
};

export default readers;
