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
  connections: "Mes connexions",
  newKey: "Nouvelle clé d'API",
  noConnection: "Aucune connexion",
  noConnectionHelp: "Une clé d'API laisse une application travailler à votre place, avec un de vos profils d'accès. Un agent, comme Claude, se connecte sans clé.",
  /** Before the link to the contract of the API. */
  forDevelopers: "Une application écrite par vous ou par un prestataire ?",
  documentation: "Documentation de l'API",
  kinds: { key: "Clé d'API", agent: "Agent" },
  kind: "Type",
  profile: "Profil d'accès",
  end: "Fin",
  endless: "Sans fin",
  lastCall: "Dernier appel",
  never: "jamais",
  state: "État",
  states: { active: "Active", suspended: "Suspendue", ended: "Finie", cut: "Coupée" },
  suspended: "Votre rôle ne permet plus de créer une clé d'API. Vos clés sont suspendues, et reprendront si ce droit vous est rendu.",
  usedBy: (names: string) =>
    `Utilisé par : ${names}.`,
  notUsed: "Utilisé par : aucune connexion.",
  inUse: (count: number, names: string) =>
    count === 1
      ? `Une connexion utilise ce profil : ${names}. Le changement s'applique à son prochain appel.`
      : `${count} connexions utilisent ce profil : ${names}. Le changement s'applique à leur prochain appel.`,
  successor: (count: number) =>
    count === 1 ? "Une connexion l'utilise. Quel profil le remplace ?" : `${count} connexions l'utilisent. Quel profil le remplace ?`,
  profileFirst: "Commencez par un profil d'accès",
  profileFirstHelp: "Il dit ce que la clé pourra faire. Vous reviendrez ensuite à la clé.",
  keyExample: "Exemple : Site web",
  keyName: "Le nom de l'application qui s'en sert. Il apparaît dans l'historique des fiches.",
  ends: { days: "Dans 90 jours", year: "Dans 1 an", date: "À une date", never: "Sans fin" },
  lastDay: "Dernier jour",
  until: (day: string) =>
    `Elle marchera jusqu'au ${day} inclus.`,
  endlessHelp: "Elle marchera jusqu'à ce que vous la coupiez.",
  createKey: "Créer la clé",
  ready: "Votre clé est prête",
  copyNow: "Copiez-la maintenant : elle ne sera plus jamais affichée.",
  key: "Clé d'API",
  copiedKey: "J'ai copié la clé",
  leavingKey: "Cette clé ne sera plus jamais affichée. Si vous ne l'avez pas copiée, il faudra en créer une autre.",
  stay: "Rester",
  askCut: "Couper…",
  cutOne: (name: string) =>
    `Couper « ${name} »`,
  cutTitle: (name: string) =>
    `Couper « ${name} » ?`,
  cutHelp: "Ses appels seront refusés aussitôt. Une connexion coupée ne se rétablit pas : il faudra créer une nouvelle clé.",
  cut: "Couper la connexion",
};
