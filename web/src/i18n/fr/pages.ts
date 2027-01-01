/** The pages that a company makes in its modules, from no record. */
import arrange from "./arrange.ts";
import { number } from "../words.ts";

export default {
  title: "Pages",
  add: "Nouvelle page",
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
  /** As the journal tells them: a page could be a list, before a list was placed on it. */
  kinds: {
    widgets: "Des widgets",
    list: "Une liste de fiches",
    title: "Rien : un titre du menu",
  },
  /** Beside its name. */
  /** The page of the records of an object. */
  ofRecord: (name: string) => `Fiche « ${name} »`,
  titleShort: "titre",
  addTitle: "Nouveau titre du menu",
  createTitle: "Créer le titre",
  list: "Liste",
  listDetail: "Recherche, tri, filtres et nouvelle fiche",
  listOf: (records: string) => `La liste « ${records} »`,
  listHelp:
    "Les fiches s'y cherchent, se trient, se filtrent et se créent. Chacun n'y voit que celles auxquelles il a droit.",
  /** What a list on a page shows of each record. */
  columns: "Colonnes",
  columnsHelp:
    "« Nom » reste en premier : il ouvre la fiche. « Toutes » montre aussi les champs ajoutés plus tard. Ce choix ne vaut que pour cette page.",
  whichColumns: "Montrer",
  columnChoices: { all: "Toutes", chosen: "Un choix" },
  afterName: "Après « Nom »",
  addColumn: "Ajouter une colonne",
  titleHelp: "Un titre range d'autres pages sous lui, dans le menu. Il ne s'ouvre pas.",
  titleOf: (module: string) => `Titre du menu, module « ${module} »`,
  createdTitle: "Le titre est créé. Pour ranger une page dessous, ouvrez-la et choisissez « Placée sous ».",
  under: "Placée sous",
  underHelp: "Une entrée du menu, ou un titre. Un titre se crée depuis « Nouvelle page ».",
  firstLevel: "Rien : au premier niveau",
  holds: "D'autres pages sont placées sous celle-ci : elle reste au premier niveau.",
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
    refused: "Ne vont pas sur cette page",
    refusals: {
      ...arrange.refusals,
      single:
        "Il montre une seule fiche, et cette page les montre toutes. Changez sa forme, en « Liste » par exemple, ou placez-le sur la fiche elle-même.",
    },
    addHere: "Ajouter à la page",
  },
};
