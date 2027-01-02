/** Building widgets in « Modules », apart from the pages they go on. */
import { number, plural } from "../words.ts";

export default {
  title: "Widgets",
  itsWidgets: "Ses widgets",
  create: "Nouveau widget",
  toEdit: "Pour construire des widgets",
  intro:
    "Un widget montre des données sur une fiche ou une page. Choisissez sa forme, son objet, puis ce qu'il montre.",
  chooseForm: "Choisissez une forme.",
  /** What a form looks like, before anything is chosen for it. */
  example: {
    label: "Exemple de widget",
    note: "Exemple avec des données inventées. L'objet et ce qu'il montre se choisissent ensuite.",
    titles: {
      button: "Demander une installation",
      number: "Nouvelles affaires",
      details: "En bref",
      list: "Affaires en cours",
      table: "Affaires à suivre",
      bars: "Montant par étape",
      timeline: "Dernières activités",
      rail: "Avancement",
      step_times: "Temps par étape",
    },
    detail: "ce mois-ci",
    labels: { customer: "Client", amount: "Montant", date: "Signature prévue", city: "Ville", step: "Étape", average: "En moyenne", longest: "La plus longue" },
    cities: ["Lyon", "Nantes", "Lille"],
    deals: ["Rénovation du siège", "Contrat annuel", "Extension du site"],
    steps: ["À qualifier", "Proposition", "Négociation", "Signature"],
    events: ["Appel", "Rendez-vous", "Proposition envoyée"],
  },
  previous: "Retour",
  objectHelp:
    "Vous ne choisissez pas encore la fiche : le même widget pourra servir sur plusieurs.",
  reachable: (page: string) => `Seuls les objets reliés sont là, pour : ${page}.`,
  addedBy: (tenant: string) => `Widget ajouté par ${tenant}`,
  previewWith: "Aperçu avec",
  noPreview: "L'aperçu demande le droit de construire des widgets.",
  placed: "Où il est placé",
  nowhere: "Il n'est sur aucune fiche.",
  submit: "Créer le widget",
  created: "Le widget est créé. Placez-le avec « Personnaliser la fiche ».",
  createAndReturn: "Créer et revenir à la fiche",
  saveAndReturn: "Enregistrer et revenir à la fiche",
  comeBack: (from: string) => `Une fois créé, ce widget sera ajouté dans « ${from} ».`,
  saved: "Modifications enregistrées.",
  everywhere: (name: string) => `Changer « ${name} » partout ?`,
  allChange: (count: number) => `Il est sur ${number(count)} fiches. Toutes changeront :`,
  changeAll: (count: number) =>
    count === 2 ? "Changer les deux fiches" : `Changer les ${number(count)} fiches`,
  changedBy: (name: string | null) => `${name ?? "Quelqu'un"} vient de changer ce widget`,
  placedOn: "Ces fiches le montrent :",
  removeFirst: "Retirez-le d'abord de ces fiches.",
  added: (name: string, section: string) => `« ${name} » est ajouté dans « ${section} ».`,
  change: "Changer ce qu'il montre, dans « Modules »",

  /** Those of a module of the company, and what a version of it brings. */
  ofModule: (module: string) => `Widget du module « ${module} »`,
  whichHelp: "Un widget est rangé dans le module de son objet.",
  chooseModule: "Choisissez un module.",
  changedHere: "Vous avez changé ce widget.",
  takenBack: "Le widget a repris la version du module.",
  screenOfModule: "Sa disposition est livrée avec le module. L'entreprise peut la changer ensuite.",
  arriving: "Widgets livrés par les modules",
  arrives: (module: string, count: number) =>
    `Le module « ${module} » arrive avec ${plural(count, "widget", "widgets")}.`,
  corrects: (module: string, count: number) =>
    `Le module « ${module} » corrige ${plural(count, "widget", "widgets")}.`,
  alreadyPlaced: "Déjà placé",
  toPlace: "À placer",
  on: (name: string, pages: string) => `${name}, sur : ${pages}`,
  toPlaceHelp: "Un widget livré ne se place jamais seul. Ajoutez-le avec « Personnaliser la fiche ».",
};
