/** Lists, forms and histories shared by all types of record. */
import { plural } from "../words.ts";

export default {
  record: "La fiche",
  information: "Informations",
  propertiesOf: (tenant: string) => `Propriétés de ${tenant}`,
  /** At the end of an address, of an e-mail… */
  fieldsOf: (tenant: string) => `Champs de ${tenant}`,
  noProperties: "Aucune pour l'instant.",
  seeProperties: "Voir les propriétés",
  saveRecord: "Enregistrer la fiche",

  /** The person in charge. */
  noOwner: "Sans responsable",
  accessClosed: (name: string) => `${name} (accès coupé)`,
  allOwners: "Tous les responsables",
  youByDefault: "Vous, par défaut.",

  /** Filters about the workflow of the records. */
  measured: {
    any: (what: string) => `${what} : peu importe`,
    not: (what: string) => `${what} : non`,
    tooLong: "Trop longtemps",
  },
  sort: "Trier",
  clearFilters: "Effacer les filtres",
  export: {
    title: (name: string) => `Exporter « ${name} »`,
    personal: (count: number) =>
      `${plural(count, "colonne est marquée « RGPD »", "colonnes sont marquées « RGPD »")}. Une fois exporté, le fichier ne suit plus vos droits.`,
    keep: (name: string) => `Garder « ${name} »`,
    download: "Télécharger",
    making: "Préparation…",
    tooManyHelp: "Ajoutez un filtre, ou demandez une clé d'API pour lire les données.",
  },
  pages: "Pages",
  page: (page: number, pages: number) => `Page ${page} sur ${pages}`,
  previous: "Précédent",
  next: "Suivant",
  refineSearch: "Précisez la recherche pour voir les autres.",

  asItWas: "Fiche telle qu'elle était",
  backToToday: "Revenir à aujourd'hui",
  outOfList: "Cette fiche n'apparaît plus dans la liste.",
  archiveLocked: "Archivage réservé.",
  toArchive: "Pour archiver ou restaurer",

  history: "Historique",
  seeAtThatTime: "Voir la fiche à ce moment",
  /** The history of a record, with that of those that it comes from. */
  sources: {
    of: "Sur",
    here: "Cette fiche",
    all: "Tout",
    only: "Cette fiche seulement",
    which: "Quel historique montrer",
    /** On a record that others come from: what they are follows. */
    gave: "A donné",
  },
  seeOlder: "Voir les changements plus anciens",
  created: "a créé la fiche",
  archived: "a archivé la fiche",
  restored: "a restauré la fiche",
  anonymised: "a anonymisé la fiche",
  kept: "a gardé la fiche plus longtemps",
  updated: "a modifié la fiche",
  otherChange: "a fait un changement",
  byUpdate: "Une mise à jour du CRM",
  bySupport: "Le support du CRM",
  /** « Claire Morvan, via Site web »: a program did it for them. */
  through: (name: string, connection: string) => `${name}, via ${connection}`,
  bySystem: "Le système",
  following: (person: string) => `À la suite d'une action de ${person}`,
  broughtBy: (name: string) => `De l'import « ${name} »`,
  empty: "vide",
  fieldChanged: "modifié",
  contentChanged: "contenu modifié",
  deletedProperty: "Une propriété supprimée depuis",

  changedMeanwhile: "Cette fiche a changé pendant que vous écriviez",
  changedBy: (people: string, several: boolean) =>
    `${people} ${several ? "ont" : "a"} modifié cette fiche pendant que vous écriviez`,
  changedByYouToo: "(vous l'avez changé aussi : votre saisie sera gardée)",
  nothingSaved: "Votre saisie est conservée, rien n'est encore enregistré.",
  mergeOne: "Reprendre son changement et garder ma saisie",
  mergeSeveral: "Reprendre leurs changements et garder ma saisie",
  mergeFirst: "Reprenez d'abord les changements signalés en haut de la page.",

  items: (count: number) => plural(count, "élément", "éléments"),
  /** What a single row of each record has: the billing address. */
  useFor: (field: string) => `Utiliser pour : ${field}`,
  useThisFor: (row: string, field: string) => `${row} : utiliser pour ${field}`,
  goesTo: (field: string) => `« ${field} » passe à`,
  onlyOne: "Une seule ligne par fiche : si une autre l'a, elle le perd.",
  alwaysOne: "Pour l'enlever, cochez une autre ligne.",

  staysInHistory: "L'historique en garde la trace.",

  /** On a value withdrawn from its list since. */
  toChange: "À changer",
  stillToChange: "à changer",
  notOffered: "Cette valeur n'est plus proposée.",
  noLongerOffered: (names: string, count: number) =>
    count === 1 ? `${names} n'est plus proposée.` : `${names} ne sont plus proposées.`,
  quoted: (name: string) => `« ${name} »`,
  fieldRemoved: (name: string) => `Le champ « ${name} » vient d'être retiré. Votre fiche n'est pas enregistrée.`,
  chooseAnother: "Choisir une autre valeur",
  chooseAnotherFor: (name: string) => `Choisir une autre valeur : ${name}`,
  mayStillSave: (fields: string, count: number) =>
    `Vous pouvez enregistrer. ${fields} ${count === 1 ? "reste" : "restent"} à changer.`,
};
