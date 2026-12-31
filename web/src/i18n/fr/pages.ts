/** The pages that a company makes in its modules, from no record. */
import { number } from "../words.ts";

export default {
  itsPages: "Ses pages",
  none: "Aucune page.",
  add: "Nouvelle page",
  /** Beside those that the CRM supplies. */
  madeInModules: (company: string) => `Une nouvelle page se crée dans un module de ${company}.`,
  create: "Créer la page",
  created: "La page est créée. Ajoutez une section, puis des widgets.",
  intro: "Une page rassemble des widgets. Vous la composez ensuite, et vous choisissez qui la voit.",
  atFirst: "Au départ, seul l'administrateur la voit.",
  inModule: (module: string) => `Module « ${module} »`,
  of: (module: string) => `Page du module « ${module} »`,
  titled: (name: string) => `Page « ${name} »`,
  see: "Voir la page",
  compose: "Composer la page",
  menu: "Menu de gauche",
  inMenu: "Y figurer",
  follows: "Placée après",
  last: "À la fin",
  /** What a page is made of. */
  shows: "Ce qu'elle montre",
  kinds: {
    widgets: "Des widgets",
    list: "Une liste de fiches",
    title: "Rien : un titre du menu",
  },
  listOf: (records: string) => `La liste « ${records} »`,
  listHelp:
    "Les fiches s'y cherchent, se trient, se filtrent et se créent. Chacun n'y voit que celles auxquelles il a droit.",
  titleHelp: "Un titre range d'autres pages sous lui, dans le menu. Il ne s'ouvre pas.",
  titleOf: (module: string) => `Titre du menu, module « ${module} »`,
  createdList: "La page est créée. Choisissez qui la voit.",
  createdTitle: "Le titre est créé. Pour ranger une page dessous, ouvrez-la et choisissez « Placée sous ».",
  under: "Placée sous",
  underHelp: "Une entrée du menu, ou un titre. Un titre se crée avec « Nouvelle page ».",
  firstLevel: "Rien : au premier niveau",
  holds: "D'autres pages sont placées sous celle-ci : elle reste au premier niveau.",
  set: "Régler la page",
  back: "Retour",
  link: "Lien",
  linkTo: "Lien vers une page",
  linkedTo: (page: string) => `Lien vers « ${page} »`,
  target: "Page ouverte",
  chooseTarget: "Choisissez une page.",
  linkText: "Texte du lien",
  linkTextHelp: "Vide : le nom de la page.",
  goneTarget: "Cette page n'existe plus.",
  deleteTitle: "Supprimer le titre",
  titleGoes: "Les pages placées dessous reviennent au premier niveau du menu.",
  recordsStay: "Les fiches restent.",
  seenBy: "Qui la voit",
  seenByHelp: "Chacun n'y voit que les fiches auxquelles il a droit.",
  administrator: "Il voit toutes les pages.",
  member: "Ce rôle ne change jamais.",
  which: "Lesquelles",
  everyRecord: "Toutes : cette page ne part pas d'une fiche.",
  empty: "Cette page est vide.",
  nothingForYou: "Vous n'avez accès à aucune des données de cette page.",
  elsewhere:
    "Une page se compose dans un environnement de test, puis s'applique en production avec son module.",
  notOpened: "Votre rôle ne donne pas accès à cette page.",
  delete: "Supprimer la page",
  deleted: (name: string) => `La page « ${name} » est supprimée.`,
  /** `roles`: « Administrateur et Commercial ». */
  deleteInMenu: (roles: string, count: number) =>
    count > 1 ? `Elle quitte le menu des rôles ${roles}.` : `Elle quitte le menu du rôle ${roles}.`,
  deleteHidden: (roles: string, count: number) =>
    count > 1 ? `Les rôles ${roles} ne la verront plus.` : `Le rôle ${roles} ne la verra plus.`,
  widgetsStay: "Ses widgets restent dans le module.",
  createAndReturn: "Créer et revenir à la page",
  saveAndReturn: "Enregistrer et revenir à la page",

  /** Instead of those about records, in `arrange`. */
  arrange: {
    leavingLoses: "Vos changements sur la page seront perdus.",
    changedBy: (name: string | null) => `${name ?? "Quelqu'un"} vient de changer cette page`,
    nameHelp: "Le nom ne se voit pas sur la page.",
    directly: "Directement sur la page",
    emptySection: "Section vide : elle ne se voit pas sur la page.",
    emptyTab: "Onglet vide : il ne se voit pas sur la page.",
    movedOnScreen: (name: string, place: number, count: number) =>
      `« ${name} » : place ${number(place)} sur ${number(count)} sur la page.`,
    removingHelp: (names: string, count: number) =>
      count > 1
        ? `${names} quittent cette page. Ils restent dans « Ajouter un widget ».`
        : `${names} quitte cette page. Il reste dans « Ajouter un widget ».`,
    noneSet:
      "Aucun widget ne va ici pour l'instant. Seuls ceux de ce module, et des modules cochés dans « A besoin de », sont proposés.",
    addHere: "Ajouter à la page",
  },
};
