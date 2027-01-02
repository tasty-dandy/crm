/** Those who work in a company, and the invitations. */
import { plural } from "../words.ts";

export default {
  title: "Membres",
  intro: (tenant: string) => `Ceux qui travaillent dans ${tenant}, et ce qu'ils peuvent y faire.`,
  profile: "Profil",
  withRole: (role: string) => `Donne le rôle « ${role} ».`,
  memberHelp: "Travaille sur les comptes et les contacts. Ne touche pas aux réglages.",
  administratorHelp: "Fait tout, y compris les réglages et les membres.",
  removed: "Accès coupé",
  restore: "Rendre l'accès",
  restoreLabel: (name: string) => `Rendre l'accès à ${name}`,
  askRemoval: "Couper l'accès…",
  remove: "Couper l'accès",
  removeTitle: (name: string) => `Couper l'accès de ${name} ?`,
  removeHelp: (name: string, tenant: string) =>
    `${name} ne pourra plus entrer dans ${tenant}. Son nom reste dans l'historique, et vous pourrez lui rendre l'accès.`,
  /** What someone who leaves has, and who takes it over. */
  handover: {
    role: "La personne est",
    owner: "Responsable",
    field: (field: string) => `Dans « ${field} »`,
    on: "Sur",
    takesOver: "Qui reprend",
    records: (count: number) => plural(count, "fiche", "fiches"),
    nobody: "Personne",
  },
  nobody: "Sans responsable",

  /** Those of the customer accounts too. */
  you: "Vous",
  invite: "Inviter une personne",
  emailHelp: "Vous lui enverrez vous-même le lien d'invitation.",
  createLink: "Créer le lien",
  waiting: (until: string) => `Invitation en attente, valable jusqu'au ${until}`,
  cancel: "Annuler l'invitation",
  cancelLabel: (email: string) => `Annuler l'invitation de ${email}`,
  sendLink: (email: string) => `Envoyez ce lien à ${email}`,
  link: "Lien d'invitation",
  linkHelp: "Il sert une seule fois, pendant 7 jours. Il ne sera plus affiché après cette page : si vous le perdez, annulez l'invitation et recommencez.",
  copy: "Copier le lien",
  copied: "Lien copié.",

  /** When the CRM sends it. */
  sent: (until: string) => `Invitation envoyée, valable jusqu'au ${until}`,
  sending: "Envoi en cours…",
  notSent: "L'e-mail n'est pas parti.",
  retrying: "Le CRM réessaie tout seul pendant une heure.",
  resend: "Renvoyer",
  resendLabel: (email: string) => `Renvoyer l'invitation à ${email}`,
  byHand: "Remettre un lien moi-même",
  byHandLabel: (email: string) => `Remettre moi-même un lien à ${email}`,
  renewHelp: "Renvoyer fait un nouveau lien. L'ancien ne sert plus.",
  sentHelp: "Le CRM lui envoie le lien d'invitation, valable 7 jours.",
  send: "Envoyer l'invitation",
  emailLanguage: "Langue de l'e-mail",

  /** Until when someone receives no new record. */
  absence: {
    myProfile: "Mon profil",
    title: "Nouvelles fiches",
    day: "Jusqu'au",
    mine: "Mes fiches restent à moi. Je n'en reçois plus de nouvelles jusqu'à ce jour inclus.",
    theirs: "Ses fiches restent les siennes. Plus aucune nouvelle ne lui est donnée jusqu'à ce jour inclus.",
    receives: "Reçoit de nouvelles fiches",
    receivers: "Qui reçoit de nouvelles fiches",
    managers: "Qui gère les membres peut le changer pour quelqu'un d'autre. Chacun le change aussi dans « Mon profil ».",
    until: (day: string) => `Absence jusqu'au ${day}`,
    named: (name: string, absence: string) => `${name} (${absence.toLowerCase()})`,
  },
};
