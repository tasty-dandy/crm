import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const retention: Texts["retention"] = {
  title: "Wie lange Einträge aufbewahrt werden",
  intro: "Danach werden die „DSGVO“-Felder geleert und der Eintrag archiviert. Das wird 30 Tage vorher angekündigt.",
  type: "Art des Eintrags",
  kept: "Dauer",
  since: "Gerechnet ab",
  soon: "Bald betroffen",
  actions: "Einstellung",
  years: (years) => plural(years, "Jahr", "Jahre"),
  noLimit: "Unbegrenzt",
  lastActivity: "Letzte Aktivität",
  none: "Keine",
  records: (count) => plural(count, "Eintrag", "Einträge"),
  personal: (count) => plural(count, "„DSGVO“-Feld", "„DSGVO“-Felder"),
  archived: "Archiviert",
  set: "In Modulen einstellen",
  setFor: (name) => `In Modulen einstellen: ${name}`,
  see: (name, count) =>
    `${name}: ${plural(count, "Eintrag bald betroffen", "Einträge bald betroffen")}`,
  told: (count, empties) =>
    `${plural(count, "Eintrag wird", "Einträge werden")} bald ${empties ? "anonymisiert" : "archiviert"}. Ohne Ihr Zutun geschieht es am angegebenen Datum.`,
  nobody: "Kein Eintrag. Ein Eintrag erscheint hier 30 Tage vorher.",
  activityOn: (day) => `Letzte Aktivität am ${day}.`,
  dateOn: (name, day) => `${name}: ${day}.`,
  dueOn: (day, empties) =>
    empties ? `Wird am ${day} anonymisiert.` : `Wird am ${day} archiviert.`,
  endless: (count) =>
    `Dieses Objekt hat ${plural(count, "„DSGVO“-Feld", "„DSGVO“-Felder")} und keine Dauer. Das Gesetz verlangt eine begrenzte Dauer.`,
  more: (count) => plural(count, "weiterer Eintrag", "weitere Einträge"),
  from: (count, day, empties) =>
    `${count > 1 ? "werden" : "wird"} ab dem ${day} ${empties ? "anonymisiert" : "archiviert"}.`,
  undated: (count, date) =>
    count > 1
      ? `${plural(count, "", "Einträge")} haben kein „${date}“: Sie bleiben, solange es leer ist.`
      : `1 Eintrag hat kein „${date}“: Er bleibt, solange es leer ist.`,
  sooner: "Kürzer aufbewahrte Einträge",
  by: (when, person) =>
    person ? `Am ${when} von ${person} anonymisiert.` : `Am ${when} anonymisiert.`,
  closed: "Dieser Eintrag kann nicht mehr geändert werden.",
};
export default retention;
