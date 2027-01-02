/** Those who work in a company, and the invitations. */
import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const members: Texts["members"] = {
  title: "Membri",
  intro: (tenant) => `Chi lavora in ${tenant} e che cosa può farvi.`,
  profile: "Profilo",
  withRole: (role) => `Dà il ruolo «${role}».`,
  memberHelp: "Lavora sulle aziende e sui contatti. Non tocca le impostazioni.",
  administratorHelp: "Fa tutto, comprese le impostazioni e i membri.",
  removed: "Accesso revocato",
  restore: "Ridai l'accesso",
  restoreLabel: (name) => `Ridai l'accesso a ${name}`,
  askRemoval: "Revoca l'accesso…",
  remove: "Revoca l'accesso",
  removeTitle: (name) => `Revocare l'accesso a ${name}?`,
  removeHelp: (name, tenant) =>
    `${name} non potrà più entrare in ${tenant}. Il suo nome resta nella cronologia, e Lei potrà ridargli l'accesso.`,
  /** What someone who leaves has, and who takes it over. */
  handover: {
    role: "La persona è",
    owner: "Responsabile",
    field: (field) => `In «${field}»`,
    on: "Su",
    takesOver: "Chi prende in carico",
    records: (count) => plural(count, "scheda", "schede"),
    nobody: "Nessuno",
  },
  nobody: "Senza responsabile",

  /** Those of the customer accounts too. */
  you: "Lei",
  invite: "Invita una persona",
  emailHelp: "Sarà Lei a inviarle il link di invito.",
  createLink: "Crea il link",
  waiting: (until) => `Invito in attesa, valido fino al ${until}`,
  cancel: "Annulla l'invito",
  cancelLabel: (email) => `Annulla l'invito di ${email}`,
  sendLink: (email) => `Invii questo link a ${email}`,
  link: "Link di invito",
  linkHelp: "Serve una sola volta, per 7 giorni. Non sarà più mostrato dopo questa pagina: se lo perde, annulli l'invito e ricominci.",
  copy: "Copia il link",
  copied: "Link copiato.",

  /** When the CRM sends it. */
  sent: (until) => `Invito inviato, valido fino al ${until}`,
  sending: "Invio in corso…",
  notSent: "L'e-mail non è partita.",
  retrying: "Il CRM riprova da solo per un'ora.",
  resend: "Inviare di nuovo",
  resendLabel: (email) => `Inviare di nuovo l'invito a ${email}`,
  byHand: "Consegnare un link di persona",
  byHandLabel: (email) => `Consegnare di persona un link a ${email}`,
  renewHelp: "Inviare di nuovo crea un nuovo link. Quello precedente non serve più.",
  sentHelp: "Il CRM le invia il link di invito, valido 7 giorni.",
  send: "Inviare l'invito",
  emailLanguage: "Lingua dell'e-mail",

  /** Until when someone receives no new record. */
  absence: {
    myProfile: "Il mio profilo",
    title: "Nuove schede",
    day: "Fino al",
    mine: "Le mie schede restano mie. Non ne ricevo di nuove fino a questo giorno compreso.",
    theirs: "Le sue schede restano sue. Non gliene vengono date di nuove fino a questo giorno compreso.",
    receives: "Riceve nuove schede",
    receivers: "Chi riceve nuove schede",
    managers: "Chi gestisce i membri può cambiarlo per qualcun altro. Ognuno lo cambia anche in «Il mio profilo».",
    until: (day) => `Assenza fino al ${day}`,
    named: (name, absence) => `${name} (${absence.toLowerCase()})`,
  },
};
export default members;
