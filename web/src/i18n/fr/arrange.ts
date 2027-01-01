/** Arranging a screen and its widgets. */
import { number, plural } from "../words.ts";

export default {
  customize: "Personnaliser la fiche",
  /** `screen`: « Fiche d'un compte ». */
  arranging: (screen: string) => `Vous personnalisez : ${screen}.`,
  forEveryone: "Toute l'entreprise la verra ainsi.",
  toArrange: "Pour personnaliser les fiches",
  unknown: "Cet écran n'existe pas",

  seenWith: "Voir avec",
  otherRecord: "Une autre fiche…",
  findRecord: "Chercher une fiche",
  noRecordMatch: "Aucune fiche ne correspond.",
  noRecord: "Aucune fiche à montrer pour l'instant : les widgets restent vides.",
  fixed: "Le haut de la fiche est fixe.",

  reset: "Revenir à la fiche de départ",
  resetTitle: "Revenir à la fiche de départ ?",
  resetHelp:
    "La fiche reprend tout de suite son rangement d'origine, pour toute l'entreprise. Aucun widget n'est supprimé : ils restent dans le menu « + ».",
  resetDone: "La fiche a repris son rangement d'origine.",

  leavingLoses: "Vos changements sur la fiche seront perdus.",
  keepArranging: "Continuer à personnaliser",
  leave: "Quitter",
  changedBy: (name: string | null) => `${name ?? "Quelqu'un"} vient de changer cette fiche`,
  changedHelp:
    "Rien n'est écrasé. Rechargez pour voir sa version : vos changements seront à refaire.",
  seeTheirs: "Voir sa version",
  stay: "Rester ici",
  quoted: (name: string) => `« ${name} »`,
  toFix: "Un réglage manque ou ne convient pas.",

  /** About the page itself, and where it cannot be composed. */
  ofBase: "Page du module de base",
  startsFrom: "Part de",
  suppliedBy: "Fournie par",
  byCrm: "Le CRM : elle se compose, mais ne se supprime pas",
  sameForAll: "Toute l'entreprise voit la même disposition.",
  layout: "Disposition",
  asItCame: "C'est la fiche de départ.",
  noLongerAsItCame: "Ce n'est plus la fiche de départ.",
  changedByLabel: "Changée par",
  changedAt: "Changée le",
  arranged: "modifiée",
  elsewhere: "Une fiche se compose dans un environnement de test, puis s'applique en production.",
  notOpen: "Pour composer une fiche, commencez à modifier les réglages de cet environnement.",
  createFirst: "Créez une première fiche pour la voir avec de vraies données.",
  /** `names`: « Opportunités ». */
  seenByRoles: (names: string) => `Les rôles qui ont le droit de voir : ${names}.`,

  section: "Section",
  unnamed: "Section sans nom",
  name: "Nom",
  nameHelp: "Il se voit au-dessus de la section. Sans nom, rien ne se voit.",
  arrangement: "Rangement",
  content: "Contenu",
  arrangements: { left: "Depuis la gauche", top: "Depuis le haut", tabs: "En onglets" },
  width: "Largeur",
  widths: { full: "Toute la largeur", two_thirds: "Deux tiers", half: "Moitié", third: "Un tiers" },
  size: "Taille",
  sizes: { small: "Petit", medium: "Moyen", large: "Grand" },
  position: "Place",
  within: "Dans",
  /** The screen itself, among the places where a section can go. */
  directly: "Directement sur la fiche",
  emptySection: "Section vide : elle ne se voit pas sur la fiche.",
  emptyTab: "Onglet vide : il ne se voit pas sur la fiche.",
  nothingToShow: "Vide pour l'instant : ce bloc ne se voit pas sur cette fiche.",
  nothingHere: "Rien pour l'instant.",
  addSection: "Ajouter une section",
  addWidget: "Ajouter un widget",
  tab: "Onglet",
  newTab: "Nouvel onglet",
  firstTab: "Onglet 1",
  tooDeep: "Il y aurait trop de niveaux de sections.",
  leaveTabs: "Ne plus ranger en onglets ?",
  leaveTabsHelp: "Le contenu des onglets se suivra, dans leur ordre. Seuls leurs noms disparaissent.",
  leaveTabsConfirm: "Mettre à la suite",

  up: "Monter",
  down: "Descendre",
  before: "Avant",
  after: "Après",
  /** Of a widget that leaves the page. */
  staysOffered: "Il reste proposé dans le menu « + ».",
  moveThis: (name: string) => `Déplacer « ${name} »`,
  setThis: (name: string) => `Régler « ${name} »`,
  moveHelp: "Flèches pour déplacer, ou glisser.",
  moved: (name: string, place: number, count: number, within: string) =>
    `« ${name} » : place ${number(place)} sur ${number(count)}, dans « ${within} ».`,
  movedOnScreen: (name: string, place: number, count: number) =>
    `« ${name} » : place ${number(place)} sur ${number(count)} sur la fiche.`,
  noFurther: "Impossible d'aller plus loin.",
  rename: "Renommer",
  dragHelp: "Glisser pour déplacer",
  renameHelp: "Double-clic pour renommer",
  widthOf: (name: string) => `Largeur de « ${name} »`,
  addInside: (name: string) => `Ajouter dans « ${name} »`,
  undone: "Dernier changement annulé.",
  redone: "Changement rétabli.",
  nothingToUndo: "Rien à annuler.",
  nothingToRedo: "Rien à rétablir.",
  removing: (name: string) => `Supprimer « ${name} » ?`,
  /** `names`: what is inside, « Contacts, Effectif et Client depuis ». */
  removingHelp: (names: string, count: number) =>
    count > 1
      ? `${names} quittent cette fiche. Ils restent dans le menu « + ».`
      : `${names} quitte cette fiche. Il reste dans le menu « + ».`,
  removeSection: "Supprimer la section",
  removeTab: "Supprimer l'onglet",

  addTo: (section: string) => `Dans « ${section} »`,
  noneSet: "Aucun widget ne va ici pour l'instant.",
  refused: "Ne vont pas sur cette fiche",
  /** Under each of them: what keeps it away, and what to do. */
  refusals: {
    hidden: "Vous n'avez pas accès à ses fiches.",
    object: (module: string, home: string) =>
      `Il montre des fiches du module « ${module} ». Pour l'ajouter, cochez ce module dans « A besoin de », dans « ${home} ».`,
    form: (module: string, home: string) =>
      `Sa forme vient du module « ${module} ». Pour l'ajouter, cochez ce module dans « A besoin de », dans « ${home} ».`,
    apart: (object: string) => `Aucun chemin assez court ne mène de cette fiche à : ${object}.`,
    single:
      "Il montre une seule fiche, et d'ici on en atteint plusieurs. Changez sa forme, en « Liste » par exemple.",
  },
  next: "Continuer",
  addHere: "Ajouter à la fiche",
  deleteWidget: "Supprimer le widget",

  data: "Données",
  relatedObjects: "Objets reliés",
  filter: "Filtrer",
  noObject: "Aucun objet relié ne correspond.",
  ways: (count: number) => plural(count, "chemin", "chemins"),
  thisRecord: "la fiche",
  single: "un seul",
  several: "plusieurs",
  path: "Chemin",
  /** « Contacts : 4, pour Brasserie du Quai ». */
  found: (name: string, count: number, record: string) => `${name} : ${number(count)}, pour ${record}`,
  foundInAll: (name: string, count: number) => `${name} : ${number(count)}`,
  chooseObject: "Choisissez un objet.",
  singleOnly: "Cette forme montre une seule fiche : seules les relations vers une seule fiche sont là.",
  changeObject: "Changer d'objet ?",
  changeObjectHelp: "Ce que le widget montre et son guard seront à choisir de nouveau.",
  changeObjectConfirm: "Changer d'objet",

  form: "Forme",
  what: "Quoi montrer",
  onlyIf: "Seulement si",
  all: "Tous",
  met: (count: number, total: number) => `${number(count)} sur ${number(total)}.`,
  sort: "Tri",
  usualOrder: "Ordre habituel",
  /** By kind of information: in one direction, then in the other. */
  orders: {
    text: ["de A à Z", "de Z à A"],
    number: ["du plus petit au plus grand", "du plus grand au plus petit"],
    date: ["du plus ancien au plus récent", "du plus récent au plus ancien"],
    boolean: ["d'abord non", "d'abord oui"],
    /** As its values are listed. */
    listed: ["dans l'ordre de la liste", "dans l'ordre inverse de la liste"],
  },
  limit: "Au plus",
  onClick: "Au clic",
  openRecord: "Ouvrir la fiche",
  nothing: "Rien",
  adds: "Bouton d'ajout",
  information: "Informations",
  count: "Nombre de fiches",
  sum: (name: string) => `Somme : ${name}`,
  average: (name: string) => `Moyenne : ${name}`,
  addInformation: "Ajouter une information",
  upThis: (name: string) => `Monter ${name}`,
  downThis: (name: string) => `Descendre ${name}`,

  steps: "Étapes",
  valuesOf: (name: string) => `Les valeurs de « ${name} »`,
  step: (place: number) => `Étape ${number(place)}`,
  doneIf: "Faite si",
  opensTab: "Ouvre l'onglet",
  noTab: "Aucun",
  addStep: "Ajouter une étape",
  inOrder: "Dans l'ordre",

  whenShown: "Quand le montrer",
  ifRecord: "Si la fiche",
  always: "Toujours",
  whenEmpty: "S'il est vide",
  hideIt: "Le cacher",
  showIt: "Le montrer",
  supplied: "Fourni par le CRM",
  suppliedNameHelp: "Sans nom, il garde le sien.",
  fields: "Champs",
  fieldsHelp:
    "« Tous » montre aussi les champs ajoutés plus tard. Ce choix ne vaut que pour cette page.",
  whichFields: "Montrer",
  fieldChoices: { all: "Tous", chosen: "Un choix" },
  chosenFields: "Dans cet ordre",
  addField: "Ajouter un champ",
  /** Of a widget that other pages have too. */
  alsoOn: (pages: string) =>
    `Il sert aussi ailleurs : ${pages}. Changer son contenu le change partout.`,
  saveFirst: "Enregistrez pour ouvrir ses réglages dans « Modules ».",
  notSet: "Il reste des réglages à faire.",
  titleNeeded: "Choisissez ce qui sert de titre à chaque ligne.",
  problems: {
    title: "Donnez un titre.",
    event: "Choisissez l'évènement.",
    place: "Choisissez ce qui va ici.",
    steps: "Il faut au moins 2 étapes.",
    step: "Choisissez le guard de cette étape.",
    text: "Écrivez ce texte.",
  },

  hiddenObject: "Vous ne voyez pas ces fiches : ce widget ne vous est pas montré.",
  goneWidget: "Ce widget n'existe plus. Retirez-le.",
  pick: "Sélectionnez une section, un onglet ou un widget pour le régler.",

  /** In the journal. */
  notThere: (names: string) => `Retirés : ${names}`,
};
