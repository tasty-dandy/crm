import type { DateRuleSide } from "../../api/types/DateRuleSide.ts";
import type { DateRuleUnit } from "../../api/types/DateRuleUnit.ts";
import type { Texts } from "../index.ts";

const units: Record<DateRuleUnit, [string, string]> = {
  day: ["Tag", "Tage"],
  week: ["Woche", "Wochen"],
  month: ["Monat", "Monate"],
};
const sides: Record<DateRuleSide, string> = { before: "vor", after: "nach" };

const delay = (amount: number, unit: DateRuleUnit, side: DateRuleSide) =>
  amount === 0
    ? "Am selben Tag"
    : `${amount} ${units[unit][amount === 1 ? 0 : 1]} ${side === "before" ? "vorher" : "nachher"}`;

export default {
  sentBy: "Was es auslöst",
  heardBy: "Was darauf reagiert",
  person: "Eine Person",
  date: "Ein Datum",
  add: "Datum hinzufügen",
  create: "Neues Datum",
  delay,
  rule: (amount, unit, side, date) =>
    amount === 0
      ? `Am Tag von „${date}“`
      : `${amount} ${units[unit][amount === 1 ? 0 : 1]} ${sides[side]} „${date}“`,
  when: "Wann",
  object: "Objekt",
  field: "Datumsfeld",
  noDate: "Kein Datensatz in Reichweite dieses Moduls hat ein Datumsfeld. Fügen Sie zuerst einem Objekt des Moduls ein Feld vom Typ Datum hinzu.",
  moment: "Zeitpunkt der Auslösung",
  amount: "Frist",
  unit: "Einheit",
  units: { day: "Tage", week: "Wochen", month: "Monate" },
  side: "Vorher oder nachher",
  sides,
  at: "Uhrzeit",
  timezone: "Zeitzone",
  ofCompany: (zone) => `Die des Unternehmens (${zone})`,
  ofRecord: (one) => `Die des Datensatzes: ${one}`,
  ofLink: (one, link) => `Die von: ${one} (${link})`,
  ofAddress: "Wird aus der Hauptadresse ermittelt. Ohne Adresse oder außerhalb Frankreichs gilt die des Unternehmens.",
  guard: "Nur wenn",
  noGuard: "Immer",
  guardHelp: "Wird zum Zeitpunkt der Auslösung geprüft.",
  whenPast: "Schon vorbei",
  past: { nothing: "Nichts tun", send: "Sofort auslösen" },
  pastHelp: {
    nothing: "Liegt das eingegebene Datum schon zu nah, wird das Ereignis nicht ausgelöst.",
    send: "Gilt für Daten, die ab jetzt eingegeben werden, nie für die der schon vorhandenen Datensätze.",
  },
  values: "Felder des Ereignisses",
  valuesHelp: "Was das Ereignis über den Datensatz sagt, zum Zeitpunkt der Auslösung gelesen.",
  empty: "Leer lassen",
  constant: "Immer derselbe Wert",
  others: "Andere",
  valueOf: (field) => `Wert von „${field}“`,
  gone: "Gibt es nicht mehr",
  submit: "Datum hinzufügen",
  created: "Das Datum ist hinzugefügt. Es gilt auch für die vorhandenen Datensätze.",
  saved: "Änderungen gespeichert. Die nächsten Auslösungen werden neu berechnet.",
  delete: "Dieses Datum löschen",
  deleteHelp: "Alle nächsten Auslösungen werden abgesagt.",
  departures: "Nächste Auslösungen",
  record: "Datensatz",
  leaves: "Wird ausgelöst am",
  why: "Warum",
  leavesAt: (day, time) => `${day} um ${time}`,
  leavesNot: "Wird nicht ausgelöst",
  inZone: (zone) => `Uhrzeit von ${zone}`,
  movedToday: "Datum heute geändert",
  movedYesterday: "Datum gestern geändert",
  movedOn: (day) => `Datum am ${day} geändert`,
  pastTyped: (when) => `Der ${when} war bei der Eingabe schon vorbei`,
  pastBefore: (when) => `Der ${when} war schon vorbei`,
  unmet: (guard) => `„${guard}“ traf zum Zeitpunkt der Auslösung nicht mehr zu`,
  refused: "Das Ereignis hat diese Werte abgelehnt.",
  noDeparture: "Keine Auslösung geplant. Ein Datensatz erscheint hier, sobald sein Datum eingegeben ist.",
  filling: "Die vorhandenen Datensätze werden gerade geprüft: Die Liste füllt sich von selbst.",
  hidden: "Sie dürfen diese Datensätze nicht sehen.",
  previous: "Vorherige",
  next: "Nächste",
  zones: {
    help: "Gilt überall dort, wo nichts anderes gewählt ist.",
    regions: {
      Africa: "Afrika",
      America: "Amerika",
      Antarctica: "Antarktis",
      Arctic: "Arktis",
      Asia: "Asien",
      Atlantic: "Atlantik",
      Australia: "Australien",
      Europe: "Europa",
      Indian: "Indischer Ozean",
      Pacific: "Pazifik",
    },
  },
} satisfies Texts["dates"];
