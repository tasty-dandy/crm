/** The programs that work for the members of a company, for whoever manages them. */
import { number } from "../words.ts";

export default {
  title: "Connexions API",
  search: "Chercher un nom ou une personne",
  anyKind: "Tous les types",
  filters: { active: "Actives", suspended: "Suspendues", ended: "Finies", cut: "Coupées", all: "Tous les états" },
  owner: "Propriétaire",
  count: (count: number) =>
    count === 1 ? "1 connexion" : `${count} connexions`,
  none: "Aucune connexion",
  /** The names of the two permissions, quoted. */
  noneHelp: (agent: string, key: string) =>
    `Les agents et les clés d'API de vos membres apparaîtront ici. Pour autoriser quelqu'un à en créer, cochez ${agent} ou ${key} dans son rôle.`,
  openRoles: "Ouvrir les rôles",
  noMatch: "Aucune connexion ne correspond",
  noMatchHelp: "Cherchez autre chose, ou regardez aussi celles qui ne marchent plus.",
  seeAll: "Voir toutes les connexions",
  all: "Toutes les connexions",
  gone: "Cette connexion n'existe pas",
  made: {
    key: (owner: string, day: string) =>
      `Clé d'API de ${owner}, créée le ${day}.`,
    agent: (owner: string, day: string) =>
      `Agent de ${owner}, autorisé le ${day}.`,
  },
  may: "Ce qu'elle peut faire",
  /** Once it is no longer suspended. */
  wouldDo: "Ce qu'elle pourra faire",
  over: "Plus rien : elle ne marche plus.",
  suspended: (owner: string) =>
    `Le rôle de ${owner} ne permet plus ce type de connexion. Elle est suspendue, et reprendra si ce droit lui est rendu.`,
  limited: (owner: string) =>
    `C'est son profil d'accès, limité par les droits actuels de ${owner}. Seul son propriétaire modifie ce profil, dans son espace.`,
  cutHelp: (owner: string) =>
    `Cette connexion appartient à ${owner}. Ses appels seront refusés aussitôt, et elle ne se rétablit pas.`,
  cutOn: (day: string, name: string | null) =>
    name ? `Coupée le ${day} par ${name}.` : `Coupée le ${day}.`,
  /** Under « Coupée ». */
  cutBy: (name: string) =>
    `par ${name}`,
  /** Before whom to ask. */
  toOpen: "Pour gérer les connexions API",
  /** Instead of « Active ». */
  blocked: "Seuil atteint",
  limit: "Seuil d'appels",
  perMinute: "Appels par minute, pour chaque connexion",
  limitHelp: (most: string) =>
    `Au-delà, les appels sont refusés jusqu'à la minute suivante. ${most} au plus. S'applique aussitôt, sans passer par un lot.`,
  limitSaved: "Seuil enregistré.",
  refused: (count: number, time: string) =>
    count === 1
      ? `Le seuil a été dépassé aujourd'hui : 1 appel refusé, à ${time}.`
      : `Le seuil a été dépassé aujourd'hui : ${number(count)} appels refusés, le dernier à ${time}.`,
};
