/** Those who work in a company, and the invitations. */
import type { Texts } from "../index.ts";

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
  /** « 2 comptes et 1 contact ». */
  successor: (records) => `Chi prende in carico ${records}?`,
  nobody: "Senza responsabile",
  nobodyHelp: "Può anche lasciarli senza responsabile.",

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
};
export default members;
