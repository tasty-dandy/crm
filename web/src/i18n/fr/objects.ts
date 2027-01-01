/** The screen « Modules »: the objects of each, their diagram, and the grid beside it. */
import { plural } from "../words.ts";

export default {
  title: "Modules",
  module: "Module",
  objects: "Objets",
  lists: "Listes de valeurs",
  /** What a module has, by theme. */
  groups: {
    data: "Données",
    screens: "Écrans",
    automation: "Automatismes",
    company: "Commun à toute l'entreprise",
  },
  seeAll: "Voir la liste",
  /** Back to the module where someone was. */
  backTo: (module: string) => `Vers ${module}`,
  diagramOf: (object: string) => `Diagramme de l'objet ${object}`,
  diagramOfList: (list: string) => `Diagramme de la liste ${list}`,
  tableHelp: "Flèches haut et bas pour parcourir ses champs. F2 pour renommer.",
  linkHelp: "Entrée pour voir la liaison.",
  zoomIn: "Agrandir",
  zoomOut: "Réduire",
  zoom: (percent: string) => `${percent}, revenir à la taille normale`,
  fit: "Tout voir",
  focus: "Centrer sur la sélection",
  tidy: "Remettre les tables en place",
  tidyHelp: (tenant: string) => `Les tables reprennent leur place de départ, pour tous les membres de ${tenant}.`,
  tidyConfirm: "Remettre en place",
  unkept: "Ces positions ne seront pas gardées.",
  unkeptTouch: "Sur un écran tactile, elles ne valent que pour cette visite.",
  tables: (count: number) => plural(count, "table", "tables"),
  gridWidth: "Largeur de la grille",
  hideGrid: "Masquer la grille",
  showGrid: "Afficher la grille",
  hideChoices: "Masquer la liste des objets",
  showChoices: "Afficher la liste des objets",
  choose: "Choisir",

  table: "Table",
  object: "Objet",
  part: "Table liée",
  /** Object or linked table: what the CRM guarantees about a table. */
  standard: "Standard",
  list: "Liste de valeurs",
  link: "Liaison",
  nativeField: "Champ du CRM",
  addedBy: (tenant: string) => `Champ ajouté par ${tenant}`,
  valueOf: (list: string) => `Valeur de la liste ${list}`,

  /** Types of field, in a few letters. */
  kinds: {
    text: "Texte",
    number: "Nombre",
    date: "Date",
    boolean: "Oui ou non",
    choice: "Choix",
    url: "Lien",
    country: "Pays",
    value: "Liste",
    group: "Groupe",
  },

  general: "Général",
  fields: "Champs",
  links: "Liaisons",
  translations: "Traductions",
  entry: "Saisie",
  rules: "Règles",
  usage: "Utilisation",
  itsFields: (count: string) => `Ses champs (${count})`,
  archivedFields: "Champs archivés",
  values: (count: string) => `Valeurs (${count})`,
  withdrawnValues: "Valeurs retirées",

  key: "Clé",
  history: "Historique",
  native: "Du CRM",
  added: "Ajoutés",
  several: "Plusieurs",
  place: "Place",
  first: "En premier",
  after: (name: string) => `Après ${name}`,
  group: "Groupe",
  filledOn: "Rempli sur",
  chosenOn: "Choisie sur",
  somewhere: "Au moins une fiche",
  nowhere: "Aucune fiche",
  unused: "Inutilisée",
  usedBy: "Utilisée par",
  noUser: "Aucun champ",
  archivedUser: (user: string) => `${user} (archivé)`,
  tree: "Hiérarchie",
  partOf: "Fait partie de",
  noParent: "Premier niveau",
  field: "Du champ",
  to: "Vers",

  /** The names given here are already in lower case. */
  count: (count: number, one: string, several: string) => plural(count, one, several),
  per: (one: string) => `Par ${one}`,
  exactlyOne: (one: string) => `1 ${one}`,
  oneAtMost: (one: string) => `1 ${one} au plus`,
  many: (several: string) => `Plusieurs ${several}`,
  /** At the ends of a link. */
  one: "1",
  manyShort: "n",
  removal: "Si on retire une valeur",
  onLists: "Dans la liste",
  leftOut: "Elle n'est plus proposée",
  onRecords: "Sur les fiches",
  keptThere: "Elle reste, avec « À changer »",
  open: (name: string) => `Ouvrir ${name}`,

  newFieldName: "Nom du nouveau champ",
  rename: "Double-cliquez pour renommer",
  addFieldTo: (table: string) => `Nouveau champ dans « ${table} »`,
  singularName: "Nom au singulier",
  englishMissing: "Ajoutez le nom en anglais : il sert à créer la clé.",
  addField: "Ajouter un champ",
  newField: "Nouveau champ",
  createField: "Créer le champ",
  createFieldAndAnother: "Créer et ajouter un autre",
  fieldCreated: (name: string) => `Le champ « ${name} » est créé.`,
  fieldDeleted: (name: string) => `Le champ « ${name} » est supprimé.`,
  deleteField: "Supprimer le champ",
  fieldUnused: "Aucune fiche ne l'utilise.",

  /** What opens with the right button, in the diagram. */
  menu: {
    background: "Fond du diagramme",
    addTable: "Ajouter une table",
    supplied: "Fourni par le CRM : il ne se supprime pas.",
    fieldUsed: "Des fiches ont déjà une valeur : ce champ s'archive, il ne se supprime pas.",
  },
  fieldArchived: "Champ archivé : il n'apparaît plus dans les fiches, mais ses valeurs sont gardées.",
  noField: "Aucun champ pour le moment.",

  addValue: "Ajouter une valeur",
  addValueIn: (name: string) => `Ajouter dans ${name}`,
  newValue: "Nouvelle valeur",
  valueCreated: (name: string) => `« ${name} » est ajoutée. On peut maintenant la choisir dans les fiches.`,

  withdraw: "Retirer",
  putBack: "Remettre",
  putBackThis: (name: string) => `Remettre « ${name} »`,
  withdrawing: (name: string) => `Retirer « ${name} » ?`,
  offeredNoMore: "Elle ne sera plus proposée.",
  /** `records`: « 12 comptes ». */
  keptOn: (records: string, count: number) =>
    count === 1
      ? `${records} l'a et la garde : sa fiche dira de la changer.`
      : `${records} l'ont et la gardent : leur fiche dira de la changer.`,
  onNoRecord: "Aucune fiche ne l'a.",
  partsToo: (names: string) => `Ce qu'elle contient ne sera plus proposé non plus : ${names}.`,
  others: (count: number) => plural(count, "autre valeur", "autres valeurs"),
  partsKeptOn: (records: string) => `Fiches concernées, avec ce qu'elle contient : ${records}.`,
  partsBack: (name: string) => `Remettre « ${name} » remettra aussi ce qu'elle contient.`,
  valueWithdrawn: (name: string) => `« ${name} » est retirée.`,
  valuePutBack: (name: string) => `« ${name} » est de nouveau proposée dans les fiches.`,
  withdrawnValueOf: (list: string) => `${list} · valeur retirée`,
  withdrawnOn: (day: string, person: string | null) =>
    person ? `Retirée le ${day} par ${person}.` : `Retirée le ${day}.`,
  inWithdrawn: (name: string) => `Elle fait partie de « ${name} », qui est retirée.`,
  comesBackWith: (name: string) => `Remettre « ${name} » la remet aussi.`,
  comesBackAfter: (name: string) => `Remettez d'abord « ${name} ».`,
  /** « 12 comptes l'ont encore ». */
  stillHave: (records: string, count: number) => `${records} ${count === 1 ? "l'a" : "l'ont"} encore`,

  noValue: "Aucune valeur pour le moment.",
  renameHelp: "Le nouveau nom s'affiche partout où cette valeur est utilisée.",
  moveHelp: "Ce qu'elle contient la suit.",
  keepOne: "Il faut garder au moins une valeur.",

  /** One of a list. */
  oneValue: "valeur",
  newList: "Nouvelle liste",
  listName: "Nom de la liste",
  listExample: "Exemple : Origines du contact",
  treeHelp: "Une valeur peut faire partie d'une autre.",
  answers: "Réponses",
  oneAnswer: "Une seule",
  severalAnswers: "Plusieurs",
  answersHelp: "« Plusieurs » permet de choisir plusieurs valeurs.",
  listCreated: "Le champ et sa liste sont créés. Ajoutez maintenant ses valeurs.",
  /** Asked when something is created, when the company has another language. */
  englishName: "Nom en anglais",
  englishHelp: "Sert à créer la clé.",
  proposed: "Traduit automatiquement : corrigez-le si besoin.",
  englishListName: "Nom de la liste en anglais",
  listKey: "Clé de la liste",
  keyHelp: "Créée à partir du nom en anglais. Elle ne changera plus.",
  topHelp: "« Premier niveau » ne la met dans aucune autre.",
  atEnd: "À la fin",
  addInCopy: "Ajoutez la valeur dans un environnement de test, puis appliquez-la en production.",
  changeInCopy:
    "Les réglages de la production sont verrouillés. Changez la liste dans un environnement de test, puis appliquez-la en production.",
  renameListHelp: "Les fiches ne changent pas.",
  listNameTaken: (name: string) => `« ${name} » existe déjà : choisissez un autre nom.`,
  listStays: (fields: number): string =>
    fields === 1
      ? "La liste reste tant que ce champ existe, même archivé."
      : "La liste reste tant que ces champs existent, même archivés.",
  deleteList: "Supprimer la liste",
  listUnused: (values: number) => {
    const lost = values === 1 ? " Sa valeur sera supprimée aussi." : ` Ses ${values} valeurs seront supprimées aussi.`;
    return `Aucun champ n'utilise cette liste.${values > 0 ? lost : ""}`;
  },
  listDeleted: (name: string) => `La liste « ${name} » est supprimée.`,
  /** After its last field is deleted. */
  listKept: (name: string) => `Sa liste « ${name} » reste dans « Listes de valeurs ».`,
  saved: "Modifications enregistrées.",
};
