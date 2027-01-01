import type { AutomationComingUnit } from "../../api/types/AutomationComingUnit.ts";
import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const units: Record<AutomationComingUnit, [string, string]> = {
  minute: ["Minute", "Minuten"],
  hour: ["Stunde", "Stunden"],
  day: ["Tag", "Tage"],
};
const time = (amount: number, unit: AutomationComingUnit) => plural(amount, ...units[unit]);

const coming: Texts["coming"] = {
  tab: "Demnächst",
  tomorrow: "Morgen",
  near: (when, day) => `${when}, ${day}`,
  late: "Verspätet",
  held: "Die Einstellungen werden gerade geändert. Bis dahin wird nichts ausgelöst.",
  help: "Ändert sich das Datum im Datensatz, verschiebt sich die Auslösung von selbst. Danach verlässt sie diese Liste und steht im Protokoll.",
  empty: "Nichts ist geplant",
  emptyHelp: "Ein Ereignis kann an einem Datum von selbst ausgelöst werden. Das wird in einem Modul eingestellt, beim Ereignis, unter „Was es auslöst“.",
  none: "Keine Auslösung entspricht den Filtern",
  noneHelp: "Versuchen Sie andere Filter.",
  more: "Nächste Auslösungen ansehen",
  open: (event, record) => `Details ansehen: ${event}, ${record}`,
  gone: "Dieser Datensatz existiert nicht mehr",
  because: "Geplant, weil",
  onlyIf: "Nur wenn",
  time: "Uhrzeit",
  at: (time, zone) => `${time}, Uhrzeit von ${zone}`,
  launches: "Was es starten wird",
  launchesNothing: "Nichts hört auf dieses Ereignis",
  setIn: "Eingestellt in",
  date: "Datum",
  isOn: (date, day) => `„${date}“ ist der ${day}`,
  guard: (name) => `„${name}“, zum Zeitpunkt der Auslösung geprüft`,
  inEvent: (module, event) => `Modul „${module}“, Ereignis „${event}“`,
  inAutomation: (module, automation) => `Modul „${module}“, Automatisierung „${automation}“`,
  deleted: (setting) => `${setting}, inzwischen gelöscht`,
  goesOn: (automation) => `Fortsetzung der Automatisierung „${automation}“`,
  anyAutomation: "Fortsetzung einer Automatisierung",
  service: "Dienst",
  waits: {
    started: (amount, unit, service) => `${time(amount, unit)} nach dem Start von „${service}“`,
    succeeded: (amount, unit, service) => `${time(amount, unit)} nach „${service}“`,
    failed: (amount, unit, service) => `${time(amount, unit)} nach dem Fehler von „${service}“`,
    start: (amount, unit) => `${time(amount, unit)} nach ihrem Beginn`,
  },
  asksToWait: (wait) => `Die Automatisierung wartet: ${wait}`,
  next: (service) => `Dienst „${service}“`,
  ends: "Ende der Automatisierung",
};

export default coming;
