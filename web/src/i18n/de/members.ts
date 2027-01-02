/** Those who work in a company, and the invitations. */
import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const members: Texts["members"] = {
  title: "Mitglieder",
  intro: (tenant) => `Wer bei ${tenant} arbeitet und was die Einzelnen dort tun können.`,
  profile: "Profil",
  withRole: (role) => `Gibt die Rolle „${role}“.`,
  memberHelp: "Arbeitet mit Firmen und Kontakten. Ändert keine Einstellungen.",
  administratorHelp: "Darf alles, auch Einstellungen und Mitglieder verwalten.",
  removed: "Zugang entzogen",
  restore: "Zugang zurückgeben",
  restoreLabel: (name) => `${name} den Zugang zurückgeben`,
  askRemoval: "Zugang entziehen…",
  remove: "Zugang entziehen",
  removeTitle: (name) => `${name} den Zugang entziehen?`,
  removeHelp: (name, tenant) =>
    `${name} kommt dann nicht mehr in ${tenant} hinein. Der Name bleibt im Verlauf, und Sie können den Zugang zurückgeben.`,
  /** What someone who leaves has, and who takes it over. */
  handover: {
    role: "Die Person ist",
    owner: "Verantwortlich",
    field: (field) => `In „${field}“`,
    on: "Bei",
    takesOver: "Wer übernimmt",
    records: (count) => plural(count, "Datensatz", "Datensätze"),
    nobody: "Niemand",
  },
  nobody: "Niemand verantwortlich",

  /** Those of the customer accounts too. */
  you: "Sie",
  invite: "Person einladen",
  emailHelp: "Den Einladungslink senden Sie ihr selbst.",
  createLink: "Link erstellen",
  waiting: (until) => `Einladung offen, gültig bis ${until}`,
  cancel: "Einladung widerrufen",
  cancelLabel: (email) => `Einladung von ${email} widerrufen`,
  sendLink: (email) => `Senden Sie diesen Link an ${email}`,
  link: "Einladungslink",
  linkHelp: "Er gilt einmal, 7 Tage lang. Nach dieser Seite wird er nicht mehr angezeigt: Wenn Sie ihn verlieren, widerrufen Sie die Einladung und beginnen Sie neu.",
  copy: "Link kopieren",
  copied: "Link kopiert.",

  /** When the CRM sends it. */
  sent: (until) => `Einladung gesendet, gültig bis ${until}`,
  sending: "Wird gesendet…",
  notSent: "Die E-Mail wurde nicht gesendet.",
  retrying: "Das CRM versucht es eine Stunde lang von selbst erneut.",
  resend: "Erneut senden",
  resendLabel: (email) => `Einladung erneut an ${email} senden`,
  byHand: "Link selbst weitergeben",
  byHandLabel: (email) => `Link selbst an ${email} weitergeben`,
  renewHelp: "Erneutes Senden erstellt einen neuen Link. Der alte gilt nicht mehr.",
  sentHelp: "Das CRM sendet ihr den Einladungslink, 7 Tage gültig.",
  send: "Einladung senden",
  emailLanguage: "Sprache der E-Mail",

  /** Until when someone receives no new record. */
  absence: {
    myProfile: "Mein Profil",
    title: "Neue Einträge",
    day: "Bis",
    mine: "Meine Einträge bleiben bei mir. Bis einschließlich dieses Tages erhalte ich keine neuen.",
    theirs: "Ihre Einträge bleiben bei dieser Person. Bis einschließlich dieses Tages erhält sie keine neuen.",
    receives: "Erhält neue Einträge",
    receivers: "Wer neue Einträge erhält",
    managers: "Wer die Mitglieder verwaltet, kann es für jemand anderen ändern. Jeder ändert es auch unter „Mein Profil“.",
    until: (day) => `Abwesend bis ${day}`,
    named: (name, absence) => `${name} (${absence})`,
  },
};
export default members;
