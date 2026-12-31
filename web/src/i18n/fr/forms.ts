/** The forms that a tenant writes in a module, in TypeScript. */
import { enumeration, number } from "../words.ts";

export default {
  itsForms: "Ses formes, avec du code",
  none: "Aucune forme.",
  create: "Nouvelle forme",
  kind: (module: string) =>
    `Forme du module « ${module} »`,
  toEdit: "Pour écrire des formes",
  intro: "Une forme dessine un widget avec son propre code, dans un cadre à part.",
  code: (name: string) =>
    `Code de ${name}`,
  files: "Fichiers",
  drop: "Déposer un fichier",
  dropHelp: "Un fichier .ts, .js ou .mjs, écrit ailleurs. Une bibliothèque se dépose à côté : rien ne vient d'internet.",
  notCode: (names: string) =>
    `Ce n'est pas un fichier .ts, .js ou .mjs : ${names}.`,
  replace: (name: string) =>
    `Remplacer le code de « ${name} » ?`,
  replaceHelp: "Il y a déjà du code. S'il est remplacé, ce qui n'est pas enregistré est perdu.",
  replaceConfirm: "Remplacer le code",
  beside: (name: string) =>
    `Ajouter « ${name} » à côté`,
  besideHelp: (name: string) =>
    `À côté, le code l'utilise avec import … from "./${name}".`,
  line: (line: number, text: string) =>
    `Ligne ${number(line)} : ${text}`,
  preview: "Aperçu avec de vraies données de l'environnement de test",
  previewObject: "Fiches montrées",
  toFill: "Une place obligatoire n'a rien à montrer avec cet objet : choisissez-en un autre.",
  changeCode:
    "Changer le code, c'est faire une nouvelle version du module, dans un environnement de test.",
  places: "Ses places",
  place: (name: string) =>
    `Place « ${name} »`,
  newPlace: "Nouvelle place",
  addPlace: "Ajouter une place",
  placeKey: "Nom dans le code",
  placeType: "Reçoit",
  types: {
    text: "Texte",
    number: "Nombre",
    date: "Date",
    boolean: "Oui ou non",
  },
  required: "Obligatoire",
  removePlace: "Retirer cette place",
  rights: "Ce qu'elle a le droit de faire",
  rightNames: {
    open: "Ouvrir une fiche",
    create: "Créer une fiche",
    position: "Lire la position de l'appareil",
  },
  never: "Toujours interdit : aller sur internet, lire le reste de la page, utiliser votre connexion.",
  submit: "Créer la forme",
  created: "La forme est créée. Elle est dans la liste « Forme » des widgets.",
  saved: "Modifications enregistrées.",
  toFix: "Corrigez ce qui est en rouge.",
  delete: "Supprimer la forme",
  unused: "Aucun widget ne l'utilise.",
  concerned: "Des widgets sont concernés",
  concernedHelp: "Ce qu'ils montraient dans une place retirée ou changée s'en va. Une nouvelle place obligatoire reste à remplir.",
  saveAnyway: "Enregistrer quand même",
  changedBy: (name: string | null) =>
    `${name ?? "Quelqu'un"} vient de changer cette forme`,
  stuck: "Ce widget ne répond plus.",
  failed: "Ce widget a rencontré une erreur.",
  unknownPlace: (place: string, places: string[]) =>
    `La place « ${place} » n'existe pas. ${places.length > 1 ? "Les places sont" : "La place est"} ${enumeration(places.map((one) => `« ${one} »`))}.`,
  drawsNothing: "Le code ne donne aucun dessin à « widget ».",
  refused: (action: string) =>
    `Action refusée : ${action}. Cochez-la dans « Ce qu'elle a le droit de faire » si elle en a besoin.`,
  allowed: (action: string) =>
    `Action autorisée : ${action}. L'aperçu ne quitte pas cette page.`,
  noPosition: "La position de l'appareil n'est pas disponible.",
  contains: (module: string) =>
    `Le module « ${module} » contient du code.`,
  containsHelp: "Il ne marchera en production que si vous l'acceptez, et tant que personne ne le change.",
  can: "Elle peut :",
  canNothing: "Elle ne fait que montrer ses données.",
  seeCode: "Voir le code",
  seeChanges: "Voir ce qui change",
  hideCode: "Masquer le code",
  asksMore: (actions: string) =>
    `Nouveau : elle demande aussi à ${actions}.`,
  accept: "J'accepte ce code et ce qu'il peut faire",
  toAccept: "Acceptez chaque code avant de le mettre en production.",
  unchangedLines: (count: string) =>
    `${count} lignes sans changement`,
  removed: (name: string) =>
    `Fichier retiré : ${name}`,
};
