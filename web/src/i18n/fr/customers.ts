/** Customer accounts, and what they may use. */
import { plural } from "../words.ts";

export default {
  title: "Comptes clients",
  intro: "Donnez à chaque compte client de quoi créer ses entreprises.",
  none: "Aucun compte client pour l'instant. Chaque personne qui s'inscrit crée le sien.",
  createdBy: (name: string, email: string, when: string) => `Créé par ${name} (${email}). ${when}.`,
  without: "Sans ressources",
  allocate: "Attribuer des ressources",
  allocateThis: "Attribuer",
  tenants: "Nombre d'entreprises",
  tenantsOf: (count: number, max: number) =>
    `${plural(count, "entreprise", "entreprises")} sur ${max}`,
  spaceOf: (used: string, space: string) => `${used} sur ${space}`,
  unknownUse: "Espace occupé inconnu",
  space: "Espace pour toutes, en Go",
  server: "Serveur des prochaines entreprises",
  left: (size: string) => `${size} à attribuer`,
  noSpace: "Espace à régler",
  over: (left: string) => `Ce serveur n'a que ${left} à attribuer. Vous pouvez continuer, mais il pourrait se remplir.`,
  fewer: (count: number) =>
    `Ce compte client a déjà ${plural(count, "entreprise", "entreprises")}. Aucune ne sera supprimée, mais il ne pourra plus en créer.`,
  less: (used: string) => `Ses entreprises occupent déjà ${used}. Rien ne sera supprimé.`,
  moved: "Ses entreprises actuelles restent sur leur serveur. Seules les prochaines iront sur celui-ci.",
  allocated: (size: string) => `${size} attribués à des comptes clients`,
  inUse: "Ce serveur est attribué à des comptes clients : il ne peut pas être retiré.",
};
