/** What members get in one go, and how to choose it. */
import { number } from "../words.ts";

export default {
  title: "Profils",
  intro: (tenant: string) =>
    `Ce que reçoit chaque personne qui travaille dans ${tenant}. Un profil donne un rôle, parfois une équipe, et il se choisit dans « Membres ».`,
  create: "Créer un profil",
  example: "Exemple : Commercial terrain",
  role: "Rôle",
  roleHelp: "Ce qu'il permet de faire. Les rôles se règlent dans « Rôles ».",
  team: "Équipe",
  teamHelp: "Celle des personnes qui ont ce profil. Les équipes se règlent dans « Équipes ».",
  noTeam: "Aucune équipe",
  onlyPresets: "Ce profil est toujours là : seuls ses presets changent.",
  appliesTo: (count: number) =>
    count === 1
      ? "Vos changements s'appliqueront aussitôt à la personne qui a ce profil."
      : `Vos changements s'appliqueront aussitôt aux ${number(count)} personnes qui ont ce profil.`,
  submit: "Créer le profil",
  askDeletion: "Supprimer le profil…",
  delete: "Supprimer le profil",
  /** The next profile is chosen just below. */
  successor: (count: number) =>
    count === 1
      ? "La personne qui a ce profil passera à"
      : `Les ${number(count)} personnes qui ont ce profil passeront à`,
  successorOfOthers: "Les invitations en attente et les accès coupés qui ont ce profil passeront à",
  changesAtOnce: "Les droits changeront aussitôt.",
  othersToo: "Les invitations en attente et les accès coupés suivent aussi.",
  unused: "Personne n'a ce profil.",
};
