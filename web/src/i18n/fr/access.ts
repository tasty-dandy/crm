/** What a person lets applications and agents do for them. */

export default {
  title: "Accès API",
  intro: (tenant: string) =>
    `Ce que vous laissez une application ou un agent faire à votre place dans ${tenant}. Un profil d'accès ne dépasse jamais vos droits.`,
  mine: "Mes profils d'accès",
  create: "Nouveau profil d'accès",
  empty: "Aucun profil d'accès",
  emptyHelp: "Un profil d'accès dit ce qu'une application ou un agent peut faire à votre place. Il ne dépasse jamais vos droits. Créez-en un ou plusieurs, et réutilisez-les.",
  example: "Exemple : Lecture seule",
  choose: "Vous ne voyez que vos droits. Décochez ceux que l'application ne doit pas avoir.",
  /** Under the table, then instead of a box for those who cannot see it. */
  missing: "« – » : vous n'avez pas ce droit, vous ne pouvez pas le donner.",
  notYours: "vous n'avez pas ce droit",
  noRight: "Votre rôle ne vous donne encore aucun droit à mettre dans un profil d'accès.",
  /** `rights`: « Comptes : archiver ». */
  lost: (count: number, rights: string) =>
    count === 1
      ? `Vous n'avez plus ce droit : ${rights}. Il est sans effet, et reprendra s'il vous est rendu.`
      : `Vous n'avez plus ces droits : ${rights}. Ils sont sans effet, et reprendront s'ils vous sont rendus.`,
  gained: (count: number, rights: string) =>
    count === 1
      ? `Un nouveau droit vous a été donné depuis : ${rights}. Il n'est pas coché.`
      : `De nouveaux droits vous ont été donnés depuis : ${rights}. Ils ne sont pas cochés.`,
  submit: "Créer le profil d'accès",
  askDeletion: "Supprimer le profil d'accès…",
  delete: "Supprimer le profil d'accès",
  unused: "Aucune connexion ne l'utilise.",
  /** Before whom to ask. */
  toOpen: "Pour créer des profils d'accès",
};
