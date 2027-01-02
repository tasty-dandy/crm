/** What people may do in a company, and how to choose it. */
import { number, plural } from "../words.ts";

export default {
  title: "Rôles",
  intro: (tenant: string) =>
    `Ce que chacun peut faire dans ${tenant}. Un rôle se donne à un profil, et un profil à chaque membre.`,
  create: "Créer un rôle",
  example: "Exemple : Commercial",
  allows: "Ce qu'il permet",
  /** What is done with the records of a type, after its name and at the top of a column. */
  read: "voir",
  write: "créer et modifier",
  archive: "archiver",
  merge: "fusionner",
  /** Where a part of a record cannot be archived on its own. */
  asRecord: "avec la fiche",
  /** Which records a role lets see: after the name of a type, its choices, and in one line. */
  seen: "fiches vues",
  scopes: { all: "Toutes", team: "Celles de l'équipe", own: "Les siennes" },
  limits: { team: "fiches de l'équipe", own: "ses fiches" },
  scopeHelp:
    "« Celles de l'équipe » : les fiches dont le responsable est dans la même équipe. L'équipe vient du profil. Sans équipe, chacun ne voit que ses propres fiches. Une fiche sans responsable n'est vue que par ceux qui les voient toutes.",
  /** When the company made some objects. */
  newObjects: "Au départ, seul l'administrateur voit un nouvel objet ou une nouvelle page. Il l'ouvre aux rôles qu'il choisit.",
  everything: "tout",
  nothing: "Ne permet encore rien.",
  always: "Toujours là",
  people: (count: number) =>
    count ? plural(count, "personne", "personnes") : "Personne",
  appliesTo: (count: number) =>
    count === 1
      ? "Vos changements s'appliqueront aussitôt à la personne qui a ce rôle."
      : `Vos changements s'appliqueront aussitôt aux ${number(count)} personnes qui ont ce rôle.`,
  submit: "Créer le rôle",
  askDeletion: "Supprimer le rôle…",
  delete: "Supprimer le rôle",
  /** The next role is chosen just below. */
  successor: (count: number) =>
    count === 1
      ? "Le profil qui a ce rôle passera à"
      : `Les ${number(count)} profils qui ont ce rôle passeront à`,
  changesAtOnce: "Les droits changeront aussitôt.",
  unused: "Aucun profil n'a ce rôle.",
  used: (names: string[]) => `Ces réglages utilisent ce rôle : ${names.join(", ")}. Retirez-le d'abord de leurs boutons.`,
};
