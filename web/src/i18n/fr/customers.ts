/** Customer accounts, and what they may use. */
import { plural } from "../words.ts";

export default {
  title: "Comptes clients",
  intro: "Donnez à chaque compte client de quoi créer ses entreprises.",
  none: "Aucun compte client pour l'instant. Chaque personne qui s'inscrit crée le sien.",
  createdBy: (name: string, email: string, when: string) => `Créé par ${name} (${email}). ${when}.`,
  without: "Sans ressources",
  allocate: "Attribuer des ressources",
  allocateThis: "Attribuer",
  tenants: "Nombre d'entreprises",
  tenantsOf: (count: number, max: number | null) =>
    `${plural(count, "entreprise", "entreprises")}${max === null ? ", sans limite" : ` sur ${max}`}`,
  unlimited: "Sans limite",
  spaceOf: (used: string, space: string) => `${used} sur ${space}`,
  unknownUse: "Espace occupé inconnu",
  space: "Espace pour toutes, en Go",
  server: "Serveur des prochaines entreprises",
  left: (size: string) => `${size} à attribuer`,
  noSpace: "Espace à régler",
  over: (left: string) => `Ce serveur n'a que ${left} à attribuer. Vous pouvez continuer, mais il pourrait se remplir.`,
  fewer: (count: number) =>
    `Ce compte client a déjà ${plural(count, "entreprise", "entreprises")}. Aucune ne sera supprimée, mais il ne pourra plus en créer.`,
  less: (used: string) => `Ses entreprises occupent déjà ${used}. Rien ne sera supprimé.`,
  moved: "Ses entreprises actuelles restent sur leur serveur. Seules les prochaines iront sur celui-ci.",
  copies: {
    title: "Copies",
    help: "Une copie sert à essayer des réglages sans toucher à la production.",
    allowed: "Autoriser les copies",
    count: "Nombre de copies",
    space: "Espace pour toutes les copies, en Go",
    servers: "Serveurs où les copies peuvent aller",
    of: (count: number, max: number | null) =>
      `${plural(count, "copie", "copies")}${max === null ? ", sans limite" : ` sur ${max}`}`,
    over: (server: string, left: string) =>
      `${server} n'a plus que ${left} à attribuer aux copies. Vous pouvez continuer, mais il pourrait se remplir.`,
    fewer: (count: number) =>
      `Ce compte client a déjà ${plural(count, "copie", "copies")}. Aucune ne sera supprimée, mais il ne pourra plus en créer.`,
    less: (used: string) => `Ses copies occupent déjà ${used}. Rien ne sera supprimé.`,
    levels: { soon_full: "Copies bientôt pleines", full: "Copies pleines", blocked: "Saisie bloquée dans les copies" },
  },
  allocated: (size: string) => `${size} attribués à des comptes clients`,
  inUse: "Ce serveur est attribué à des comptes clients : il ne peut pas être retiré.",
  levels: { soon_full: "Bientôt plein", full: "Espace plein", blocked: "Saisie bloquée" },
  addSpace: "Ajouter de l'espace",
  addSpaceTo: (name: string) => `Ajouter de l'espace à ${name}`,
  warnings: {
    soon_full: "L'espace est bientôt plein.",
    full: "L'espace est plein.",
    blocked: "La saisie est bloquée.",
    soonHelp: "Demandez plus d'espace avant d'atteindre la limite.",
    fullHelp: (limit: string) =>
      `À ${limit}, plus personne ne pourra enregistrer. Vous ne pouvez plus créer d'entreprise.`,
    blockedHelp:
      "Vos équipes peuvent consulter et supprimer, mais plus rien enregistrer, jusqu'à ce qu'un administrateur du CRM ajoute de l'espace.",
    blockedForMembers:
      "L'espace de votre entreprise est plein. Vous pouvez consulter et supprimer, mais plus rien ajouter ni modifier. Prévenez l'administrateur de votre entreprise.",
  },
  mine: {
    tenants: "Entreprises",
    countOf: (count: number, max: number | null) =>
      max === null ? `${count}, sans limite` : `${count} sur ${max}`,
    space: "Espace",
    free: (size: string) => `${size} disponibles`,
    first: "Créez votre première entreprise",
    full: (max: number) =>
      `Votre compte client a atteint sa limite : ${plural(max, "entreprise", "entreprises")}. Pour en créer une autre, demandez à l'administrateur du CRM.`,
    yoursToGive: "C'est à vous de lui donner un serveur et de l'espace, puisque vous administrez ce CRM.",
    administrator: "Vous administrez ce CRM.",
    own: "Vos propres entreprises",
    ownHelp: "Pour créer des entreprises, il faut un compte client. Vous pouvez en avoir un aussi.",
    noAccess: "Vous n'y avez pas accès",
    notOpen: "Sa création n'est pas terminée",
    letIn: "Me donner accès",
    letInLabel: (tenant: string) => `Me donner accès à ${tenant}`,
    elsewhere: "Dans d'autres comptes clients",
  },
  change: (name: string) => `${name}, changer de compte client`,
  admins: {
    title: "Administrateurs",
    intro: (customer: string) => `Ils créent les entreprises de ${customer} et suivent leur espace.`,
    alone: "Personne d'autre n'administre ce compte client. Invitez une deuxième personne, pour qu'il reste géré en cas d'absence ou de départ.",
    removeLabel: (name: string) => `Retirer ${name}`,
    removeTitle: (name: string) => `Retirer ${name} ?`,
    removeHelp: (name: string, customer: string) =>
      `${name} ne pourra plus créer d'entreprise pour ${customer}, ni inviter d'administrateur.`,
    accessKept: "Ses accès aux entreprises ne changent pas.",
    join: (customer: string) => `Administrer ${customer}`,
    invitedBy: (name: string) =>
      `${name} vous invite à administrer ce compte client : créer ses entreprises et suivre leur espace.`,
    accept: "Accepter l'invitation",
  },
};
