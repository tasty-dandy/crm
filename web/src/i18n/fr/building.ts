/** Building widgets in « Modules », apart from the pages they go on. */
import { number } from "../words.ts";

export default {
  itsWidgets: "Ses widgets",
  none: "Aucun widget.",
  noneHelp: "Créez-en un, puis placez-le sur une fiche.",
  create: "Nouveau widget",
  toEdit: "Pour construire des widgets",
  intro:
    "Un widget montre des données sur une fiche. Choisissez sa forme, son objet, puis ce qu'il montre.",
  chooseForm: "Choisissez une forme.",
  previous: "Retour",
  objectHelp:
    "Vous ne choisissez pas encore la fiche : le même widget pourra servir sur plusieurs.",
  reachable: (page: string) => `Seuls les objets reliés sont là, pour : ${page}.`,
  addedBy: (tenant: string) => `Widget ajouté par ${tenant}`,
  keepsObject: "Il est placé sur une fiche : il garde son objet.",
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
  add: "Ajouter à la fiche",
  added: (name: string, section: string) => `« ${name} » est ajouté dans « ${section} ».`,
  change: "Changer ce qu'il montre, dans « Modules »",
};
