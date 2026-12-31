/** The steps that records go through. */
import { plural } from "../words.ts";

export default {
  title: "Workflows",
  itsWorkflows: "Ses workflows",
  seeAll: "Voir le tableau",
  none: "Aucun workflow.",
  intro: "Un workflow fait avancer une fiche étape par étape : il démarre quand quelque chose arrive, puis un bouton ou un évènement la fait passer à l'étape suivante.",
  create: "Nouveau workflow",
  submit: "Créer le workflow",
  kind: (module: string) => `Workflow du module « ${module} »`,
  workflow: "Workflow",
  created: "Le workflow est créé. Ajoutez ses autres étapes.",
  saved: "Modifications enregistrées.",
  delete: "Supprimer le workflow",
  deleteHelp: "Plus aucune fiche ne le démarrera. Celles qui sont en cours le finissent.",

  about: "Porte sur",
  aboutHelp: "Ne change plus ensuite.",
  noObject: "Ce module ne peut suivre aucune fiche. Ajoutez-lui un objet, ou cochez dans « A besoin de » le module qui en a un.",
  steps: "Étapes",
  inProgress: "Fiches en cours",
  onVersion: (version: number, count: string) => `${count} sur la version ${version}`,
  notSeen: "Vous ne voyez pas ces fiches",
  keyHelp: "En anglais : minuscules sans accent, chiffres et « _ ». Ne change plus ensuite.",

  startsWhen: "Démarre quand",
  start: (when: string) => `Départ : ${when}`,
  startNumber: (rank: number) => `Départ ${rank}`,
  event: "Évènement",
  chooseEvent: "Choisir un évènement",
  changedField: "Quel champ change (facultatif)",
  changedFieldHelp: "Vide : n'importe quelle modification compte.",
  from: "Passe de",
  to: "à",
  /** Instead, for a list with several values. */
  loses: "Perd la valeur",
  receives: "Reçoit la valeur",
  anyValue: "Vide : n'importe quelle valeur.",
  changes: {
    any: (field: string) => `${field} change`,
    from: (field: string, from: string) => `${field} n'est plus ${from}`,
    to: (field: string, to: string) => `${field} devient ${to}`,
    both: (field: string, from: string, to: string) => `${field} passe de ${from} à ${to}`,
  },
  /** Of a list with several values. */
  valueMoves: {
    from: (field: string, from: string) => `${field} perd ${from}`,
    to: (field: string, to: string) => `${field} reçoit ${to}`,
    both: (field: string, from: string, to: string) => `${field} perd ${from} et reçoit ${to}`,
  },
  /** `event`: « Modification », of an object « Compte ». */
  eventOf: (object: string, event: string) => `${object} · ${event}`,
  addStart: "Ajouter un autre départ",
  removeStart: "Retirer ce départ",
  startsHelp: "Un départ suffit. Avec plusieurs, le premier qui arrive démarre le workflow.",
  condition: "Si (facultatif)",
  noCondition: "Toujours",
  ifMet: (what: string, guard: string) => `${what}, si « ${guard} »`,
  multiple: "Peut être créé plusieurs fois sur une même fiche",
  multipleHelp: "Sinon, il ne redémarre qu'une fois fini.",

  firstStep: "Première étape",
  firstStepKey: "Sa clé",
  newStep: "Nouvelle étape",
  addStep: "Ajouter une étape",
  submitStep: "Ajouter l'étape",
  deleteStep: "Supprimer l'étape",
  firstStays: "Le workflow commence ici : cette étape ne se supprime pas.",
  stepOf: (workflow: string) => `Étape du workflow « ${workflow} »`,
  unnamed: "Sans nom",
  after: "Après l'étape",
  buttonToGo: "Bouton pour y aller",
  itsFields: "Ses champs",
  fieldCount: (count: number) => plural(count, "champ à remplir", "champs à remplir"),
  itsFieldsHelp: "Ils se remplissent sur la fiche pendant cette étape. Une fois l'étape passée, ils y restent visibles.",
  noFields: "Cet objet n'a pas encore de champ à vous.",
  waysOut: "Pour en sortir",
  isEnd: "Aucun passage : le workflow finit ici.",
  addWay: "Ajouter un passage",
  way: (step: string) => `Vers « ${step} »`,
  newWay: "Nouveau passage",
  wayFrom: (step: string) => `Passage depuis « ${step} »`,
  removeWay: "Retirer ce passage",
  backToStep: (step: string) => `Revenir à « ${step} »`,
  when: "Quand",
  whenButton: "On clique sur un bouton de la fiche",
  buttonName: "Nom du bouton",
  confirm: "Demander « Êtes-vous sûr ? »",
  otherwise: "Sinon",
  otherwiseHelp: "Ce que les gens lisent tant que la condition n'est pas remplie.",
  goesTo: "Alors, aller à",
  clicking: (button: string) => `On clique sur « ${button} »`,
  toChoose: "À choisir",
  goesElsewhere: (step: string) => `→ ${step}`,

  onSaving: "À l'enregistrement",
  makesVersion: (version: number) => `Cela crée la version ${version} du workflow.`,
  finishOn: (count: number, records: string, version: number) =>
    count > 1
      ? `Les ${records} en cours finissent sur la version ${version}.`
      : `${records} en cours finit sur la version ${version}.`,
  cannotSave: "Enregistrement impossible",
  outOfReachHelp: "Ajoutez un passage vers cette étape, ou supprimez-la.",

  /** Below the name of each workflow that looks at a guard. */
  guardInUse: "Les fiches en cours dans ces workflows sont concernées tout de suite :",
  usedIn: (workflow: string, records: string) => `${workflow} : ${records}`,

  /** On the page of a record. */
  toFill: (step: string) => `À remplir à l'étape « ${step} »`,
  since: (when: string) => `À cette étape depuis : ${when}`,
  endedAt: (when: string) => `Fini : ${when}`,
  waiting: "Mise à jour en cours…",
  seeStep: (step: string) => `Voir l'étape « ${step} »`,
  passedStep: (workflow: string, step: string) => `${workflow} · ${step}`,
  /** The values are those of this moment. */
  asOf: (when: string) => `Comme à la sortie de l'étape : ${when}`,
  noFieldThere: "Cette étape n'a pas de champ.",
  onlyNow: "Revenez à la fiche d'aujourd'hui pour voir où en sont ses workflows.",
  saveFirst: "Enregistrez d'abord ce que vous venez de saisir.",
  sure: "Êtes-vous sûr ?",
  sureHelp: (button: string, workflow: string) =>
    `« ${button} » fait changer d'étape dans le workflow « ${workflow} ».`,

  told: {
    started: (workflow: string, step: string) =>
      `a démarré le workflow « ${workflow} » à l'étape « ${step} »`,
    advanced: (workflow: string, from: string, to: string) =>
      `a fait avancer « ${workflow} » : ${from} → ${to}`,
    refused: (workflow: string) => `n'a pas redémarré le workflow « ${workflow} »`,
    already: (step: string) => `Il est déjà en cours, à l'étape « ${step} ».`,
    event: (event: string) => `Évènement : ${event}`,
    button: (button: string) => `Bouton « ${button} »`,
  },
};
