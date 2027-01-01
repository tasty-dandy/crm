/** The teams of a company, and who is in them. */
import { number } from "../words.ts";

export default {
  title: "Équipes",
  intro: (tenant: string) =>
    `Les équipes de ${tenant}. Chacun est dans celle de son profil. L'équipe ne change pas ce que chacun peut faire.`,
  create: "Créer une équipe",
  example: "Exemple : Équipe Nord",
  nameHelp: "Les personnes s'y ajoutent par leur profil, dans « Profils ».",
  noProfile: "Aucun profil n'a cette équipe",
  submit: "Créer l'équipe",
  askDeletion: "Supprimer l'équipe…",
  delete: "Supprimer l'équipe",
  leaves: (count: number) =>
    count === 1
      ? "Le profil qui a cette équipe n'en aura plus. Les droits ne changent pas."
      : `Les ${number(count)} profils qui ont cette équipe n'en auront plus. Les droits ne changent pas.`,
  unused: "Aucun profil n'a cette équipe.",
  chosenOn: (records: string) => `Cette équipe est choisie sur ${records}.`,
  replacement: "Équipe qui la remplace",
  noReplacement: "Aucune",
};
