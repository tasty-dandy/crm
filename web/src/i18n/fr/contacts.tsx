import type { ReactNode } from "react";
import { plural } from "../words.ts";

export default {
  kind: {
    edit: "Modifier le contact",
    toEdit: "Pour modifier les contacts",
    archived: "Contact archivé.",
    nowArchived: "Le contact est maintenant archivé.",
    nowRestored: "Le contact est restauré.",
    unknown: "Contact introuvable",
    unknownHelp: "Vérifiez l'adresse, ou cherchez le contact dans la liste.",
  },
  /** Its page, for those who compose it. */
  page: {
    from: "Un contact",
    seenBy: "Les rôles qui ont le droit de voir les contacts.",
    createFirst: "Créez un contact pour voir la fiche avec de vraies données.",
  },
  list: {
    search: "Rechercher un nom, un e-mail, un numéro",
    create: "Nouveau contact",
    archived: "Contacts archivés",
    noneArchived: "Aucun contact archivé",
    seeArchived: "Voir les contacts archivés",
    seeAll: "Revenir aux contacts",
    welcome: "Votre premier contact vous attend",
    welcomeHelp: "Ajoutez une personne pour commencer. Son nom suffit.",
    noMatch: "Aucun contact ne correspond",
    noMatchHelp: "Essayez un autre nom, ou moins de filtres.",
    count: (count: number) => plural(count, "contact", "contacts"),
  },
  contact: "Contact",
  noContact: "Aucun contact",
  noAccount: "Aucun compte",
  noJobTitle: "Sans fonction",
  ofAccount: (account: ReactNode) => <>Contacts de {account}</>,
  seeAll: "Voir tous les contacts",
  seeThese: (count: number) => `Voir les ${count} contacts`,

  create: "Créer le contact",
  toCreate: "Pour créer un contact",
  roleAt: (account: string) => `Son rôle chez ${account}.`,
  askedForEach: (tenant: string) => `Demandé par ${tenant} pour chaque contact.`,

  addContact: "Ajouter un contact",
  addAccount: "Ajouter un compte",
  account: "Compte",
  notKnownYet: "Cette personne n'est pas encore dans vos contacts ?",
  createOne: "Créer un contact",
  searchContact: "Rechercher un contact",
  searchAccount: "Rechercher un compte",
  noAccountFound: "Aucun compte ne correspond.",
  noContactFound: "Aucun contact ne correspond.",
  chooseInList: "Choisissez dans la liste.",
  someoneAt: (contact: string, account: string) => `${contact} chez ${account}`,
  changeLink: "Modifier le lien",
  editLink: (name: string) => `Modifier le lien : ${name}`,
  removingLink: "Retirer ce lien ?",
  removingLinkHelp: (contact: string, account: string) =>
    `${contact} ne sera plus un contact de ${account}. Les deux fiches sont conservées.`,
  removeLink: "Retirer le lien",

  accountAdded: "a ajouté un compte",
  accountRemoved: "a retiré un compte",
  jobTitleChanged: "a changé la fonction",
  linkChanged: "a modifié le lien avec un compte",

  /** Nobody can tell who it was any more. */
  anonymising: {
    title: (name: string) => `Anonymiser ${name} ?`,
    gone: "Son nom, ses e-mails, ses téléphones et ses autres données personnelles disparaissent de sa fiche, de l'historique et des messages reçus.",
    shared: (count: number) =>
      count === 1
        ? "1 message reçu parle aussi d'une autre personne."
        : `${count} messages reçus parlent aussi d'autres personnes.`,
    /** About the data of the others there. */
    sharedHelp: (count: number): string =>
      count === 1
        ? "Ses données y seront vidées aussi."
        : "Leurs données y seront vidées aussi.",
    see: "Le voir",
    final: "C'est définitif.",
    finalHelp: "Personne ne pourra revenir en arrière.",
    inactive: "Désactivée",
    by: (when: string, person: string | null) =>
      person ? `Anonymisée le ${when} par ${person}.` : `Anonymisée le ${when}.`,
    closed: "Cette fiche ne se modifie plus.",
    told: "a anonymisé la personne",
  },
  retention: {
    title: "Données personnelles",
    copy: "Dans un environnement de test, les contacts sont déjà masqués. La durée se règle en production.",
    without: "Personnes sans activité",
    after: "Anonymiser un contact après",
    years: (years: number) => (years === 1 ? "1 an sans activité" : `${years} ans sans activité`),
    help: "De 1 à 10 ans. Les comptes ne sont pas concernés.",
    activity: "Ce qui compte comme une activité :",
    activities: [
      "sa fiche est créée ou modifiée ;",
      "un rendez-vous, une opportunité ou un autre élément est lié à sa fiche ;",
      "un message reçu d'un autre logiciel parle de lui.",
    ],
    reading: "Consulter la fiche ne compte pas.",
    shorter: (years: number, count: number) => {
      const after = years === 1 ? "1 an" : `${years} ans`;
      return count === 1
        ? `Avec ${after}, 1 contact sera anonymisé dans 30 jours.`
        : `Avec ${after}, ${count} contacts seront anonymisés dans 30 jours.`;
    },
    shorterHelp: (count: number): string =>
      count === 1
        ? "C'est définitif. Vous pouvez encore le garder d'ici là."
        : "C'est définitif. Vous pouvez encore les garder d'ici là.",
    see: (count: number) => (count === 1 ? "Voir le contact" : `Voir les ${count} contacts`),
    change: (years: number) => (years === 1 ? "Passer à 1 an" : `Passer à ${years} ans`),
    added: (years: number) =>
      years === 1 ? "Anonymisés en passant à 1 an" : `Anonymisés en passant à ${years} ans`,
    soon: "Bientôt anonymisés",
    nobody: "Personne. Un contact apparaît ici 30 jours avant.",
    told: (count: number) =>
      count === 1
        ? "1 contact. Sans rien faire, il le sera à la date indiquée."
        : `${count} contacts. Sans rien faire, ils le seront à la date indiquée.`,
    noAccount: "Sans compte.",
    dates: (last: string, due: string) =>
      `Dernière activité le ${last}. Anonymisation le ${due}.`,
    kept: "a gardé le contact plus longtemps",
  },

  reach: "Coordonnées",
  noReach: "Aucun e-mail ni téléphone",
  emails: {
    label: "E-mail",
    add: "Ajouter un e-mail",
    edit: "Modifier l'e-mail",
    removing: "Retirer cet e-mail ?",
    added: "a ajouté un e-mail",
    updated: "a modifié un e-mail",
    removed: "a retiré un e-mail",
  },
  phones: {
    label: "Téléphone",
    add: "Ajouter un téléphone",
    edit: "Modifier le téléphone",
    removing: "Retirer ce téléphone ?",
    added: "a ajouté un téléphone",
    updated: "a modifié un téléphone",
    removed: "a retiré un téléphone",
  },
};
