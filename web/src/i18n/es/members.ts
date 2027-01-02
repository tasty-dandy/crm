/** Those who work in a company, and the invitations. */
import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const members: Texts["members"] = {
  title: "Miembros",
  intro: (tenant) => `Quienes trabajan en ${tenant} y lo que pueden hacer allí.`,
  profile: "Perfil",
  withRole: (role) => `Da el rol «${role}».`,
  memberHelp: "Trabaja con las cuentas y los contactos. No toca los ajustes.",
  administratorHelp: "Lo hace todo, incluidos los ajustes y los miembros.",
  removed: "Acceso retirado",
  restore: "Devolver el acceso",
  restoreLabel: (name) => `Devolver el acceso a ${name}`,
  askRemoval: "Retirar el acceso…",
  remove: "Retirar el acceso",
  removeTitle: (name) => `¿Retirar el acceso a ${name}?`,
  removeHelp: (name, tenant) =>
    `${name} ya no podrá entrar en ${tenant}. Su nombre sigue en el historial, y usted podrá devolverle el acceso.`,
  /** What someone who leaves has, and who takes it over. */
  handover: {
    role: "La persona es",
    owner: "Responsable",
    field: (field) => `En «${field}»`,
    on: "En",
    takesOver: "Quién se encarga",
    records: (count) => plural(count, "ficha", "fichas"),
    nobody: "Nadie",
  },
  nobody: "Sin responsable",

  /** Those of the customer accounts too. */
  you: "Usted",
  invite: "Invitar a una persona",
  emailHelp: "Usted mismo le enviará el enlace de invitación.",
  createLink: "Crear el enlace",
  waiting: (until) => `Invitación pendiente, válida hasta el ${until}`,
  cancel: "Anular la invitación",
  cancelLabel: (email) => `Anular la invitación de ${email}`,
  sendLink: (email) => `Envíe este enlace a ${email}`,
  link: "Enlace de invitación",
  linkHelp: "Sirve una sola vez, durante 7 días. No volverá a mostrarse después de esta página: si lo pierde, anule la invitación y empiece de nuevo.",
  copy: "Copiar el enlace",
  copied: "Enlace copiado.",

  /** When the CRM sends it. */
  sent: (until) => `Invitación enviada, válida hasta el ${until}`,
  sending: "Enviando…",
  notSent: "El correo no ha salido.",
  retrying: "El CRM lo vuelve a intentar solo durante una hora.",
  resend: "Reenviar",
  resendLabel: (email) => `Reenviar la invitación a ${email}`,
  byHand: "Entregar un enlace yo mismo",
  byHandLabel: (email) => `Entregar yo mismo un enlace a ${email}`,
  renewHelp: "Reenviar crea un nuevo enlace. El anterior deja de servir.",
  sentHelp: "El CRM le envía el enlace de invitación, válido 7 días.",
  send: "Enviar la invitación",
  emailLanguage: "Idioma del correo",

  /** Until when someone receives no new record. */
  absence: {
    myProfile: "Mi perfil",
    title: "Fichas nuevas",
    day: "Hasta el",
    mine: "Mis fichas siguen siendo mías. No recibo ninguna nueva hasta este día incluido.",
    theirs: "Sus fichas siguen siendo suyas. No se le da ninguna nueva hasta este día incluido.",
    receives: "Recibe fichas nuevas",
    receivers: "Quién recibe fichas nuevas",
    managers: "Quien gestiona los miembros puede cambiarlo por otra persona. Cada uno lo cambia también en «Mi perfil».",
    until: (day) => `Ausencia hasta el ${day}`,
    named: (name, absence) => `${name} (${absence.toLowerCase()})`,
  },
};
export default members;
