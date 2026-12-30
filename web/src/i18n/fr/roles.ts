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
};
