/** What a person sees when an agent asks to work for them. */

export default {
  title: "Autoriser un agent",
  intro: "Il travaillera à votre place, dans la limite que vous choisissez.",
  asks: (agent: string, tenant: string) => `${agent} demande l'accès à ${tenant}`,
  /** As long as no company is chosen. */
  asksAny: (agent: string) => `${agent} demande l'accès au CRM`,
  you: (name: string) => `Votre compte : ${name}.`,
  notYou: "Ce n'est pas vous ?",
  /** Before the address. */
  returnsTo: "Il reviendra à l'adresse",
  ownName: (agent: string) => `« ${agent} » est le nom qu'il se donne : vérifiez cette adresse.`,
  tenant: "Entreprise",
  choose: "Choisissez",
  production: (name: string) => `${name} (production)`,
  copyOf: (name: string, production: string) => `${name} (copie de ${production})`,
  newProfile: "Nouveau profil",
  /** Before « Comptes : voir. ». */
  can: (agent: string) => `${agent} pourra :`,
  sight: "Il ne verra que les fiches que vous voyez.",
  kept: "Ce profil sera enregistré dans votre espace, et réutilisable.",
  allow: "Autoriser",
  saveAndAllow: "Enregistrer et autoriser",
  refuse: "Refuser",
  notAllowed: (tenant: string) => `Votre rôle ne permet pas de connecter un agent à ${tenant}. Demandez à un administrateur.`,
  notAllowedAnywhere: "Aucune de vos entreprises ne vous permet de connecter un agent. Demandez à un administrateur.",
  goBack: (agent: string) => `Revenir à ${agent}`,
  address: "Adresse à donner à un agent, comme Claude",
  suspended: "Votre rôle ne permet plus de connecter un agent. Vos agents sont suspendus, et reprendront si ce droit vous est rendu.",
  cutHelp: "Ses appels seront refusés aussitôt. Une connexion coupée ne se rétablit pas : il faudra connecter l'agent de nouveau.",
};
