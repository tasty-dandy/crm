/** Those who work in a company, and the invitations. */
import type { Texts } from "../index.ts";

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
  /** « 2 comptes et 1 contact ». */
  successor: (records) => `Wer übernimmt ${records}?`,
  nobody: "Niemand verantwortlich",
  nobodyHelp: "Sie können auch niemanden als verantwortlich angeben.",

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
};
export default members;
