import { plural } from "../words.ts";

export default {
  statuses: { prospect: "Prospect", customer: "Client", inactive: "Inactif" },
  kind: {
    edit: "Modifier le compte",
    toEdit: "Pour modifier les comptes",
    archived: "Compte archivé.",
    nowArchived: "Le compte est maintenant archivé.",
    nowRestored: "Le compte est restauré.",
    unknown: "Compte introuvable",
    unknownHelp: "Vérifiez l'adresse, ou cherchez le compte dans la liste.",
  },
  /** Its page, for those who compose it. */
  page: {
    from: "Un compte",
    seenBy: "Les rôles qui ont le droit de voir les comptes.",
    createFirst: "Créez un compte pour voir la fiche avec de vraies données.",
  },
  list: {
    search: "Rechercher un nom",
    create: "Nouveau compte",
    archived: "Comptes archivés",
    noneArchived: "Aucun compte archivé",
    seeArchived: "Voir les comptes archivés",
    seeAll: "Revenir aux comptes",
    welcome: "Votre premier client vous attend",
    welcomeHelp: "Ajoutez un compte pour commencer. Quelques informations suffisent.",
    noMatch: "Aucun compte ne correspond",
    noMatchHelp: "Essayez un autre nom, ou moins de filtres.",
    count: (count: number) => plural(count, "compte", "comptes"),
  },
  allStatuses: "Tous les statuts",
  allIndustries: "Tous les secteurs",
  noIndustry: "Sans secteur",

  create: "Créer le compte",
  toCreate: "Pour créer un compte",
  askedForEach: (tenant: string) => `Demandé par ${tenant} pour chaque compte.`,
  restLater: "Le reste se complète ensuite, depuis la fiche.",

  progress: "Avancement",
  bravo: "Bravo !",
  nowCustomer: (name: string) => `${name} est maintenant votre client.`,
  customerAgain: (name: string) => `${name} est de nouveau votre client.`,
  seeParent: "Voir le compte parent",
  hiddenParent: "Un compte que vous ne voyez pas",

  addAddress: "Ajouter une adresse",
  editAddress: "Modifier l'adresse",
  removeThisAddress: (line: string) => `Retirer l'adresse ${line}`,
  noAddress: "Aucune adresse",
  usedFor: "Utilisée pour",
  addressLine: "Adresse",
  addressMore: "Complément",
  postalCode: "Code postal",
  city: "Ville",
  country: "Pays",
  countryAtFirst: (tenant: string) => `Celui de ${tenant} au départ.`,
  withoutCountry: "Sans pays, rien n'est vérifié.",
  /** Beside an address. */
  isPrimary: "Principale",
  primaryHelp: "Sa ville s'affiche en haut de la fiche.",
  replacesPrimary: (which: string) => `Elle prendra la place de « ${which} ».`,
  /** After an address, in the history. */
  notPrimary: (which: string) => `${which} n'est plus l'adresse principale`,
  saveAddress: "Enregistrer l'adresse",
  removingAddress: "Retirer cette adresse ?",
  removeAddress: "Retirer l'adresse",
  addressAdded: "a ajouté une adresse",
  addressUpdated: "a modifié une adresse",
  addressRemoved: "a retiré une adresse",
  statusChanged: "a changé le statut",

  industries: {
    noneYet: "Aucun secteur pour l'instant. Un administrateur les crée dans « Modules ».",
    deleted: "Secteur supprimé",
  },
};
