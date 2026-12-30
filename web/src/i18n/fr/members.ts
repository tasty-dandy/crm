/** Those who work in a company, and the invitations. */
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
  /** « 2 comptes et 1 contact ». */
  successor: (records: string) => `Qui reprend ${records} ?`,
  nobody: "Sans responsable",
  nobodyHelp: "Vous pouvez aussi les laisser sans responsable.",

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
};
