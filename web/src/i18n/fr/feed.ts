/** What an administrator exposes to the programs that make reports. */
import { number, plural } from "../words.ts";

export default {
  title: "Données pour les rapports",
  subtitle: (tenant: string) =>
    `Ce qu'un logiciel comme Excel ou Power BI peut lire dans ${tenant}.`,
  seenByAll: "Qui ouvre un rapport y voit tout ce que la clé a lu, quels que soient ses propres droits ici.",
  exposed: "Données exposées",
  count: (count: number, all: number) => `${plural(count, "objet", "objets")} sur ${all}`,
  none: "Rien n'est exposé pour l'instant.",
  noneHelp:
    "Cochez les objets dont vos rapports ont besoin. Un logiciel les lira ensuite avec une clé d'API, sans jamais rien pouvoir modifier ici.",
  base: "Module de base",
  module: (name: string) => `Module ${name}`,
  /** Under the name of an object. */
  people: "Les responsables des fiches.",
  with: (tables: string) => `Avec : ${tables}.`,
  lists: (lists: string) => `Listes : ${lists}.`,
  columns: (count: number, all: number) => `${plural(count, "colonne", "colonnes")} sur ${all}`,
  choose: "Colonnes",
  columnsOf: (object: string) => `Colonnes de « ${object} »`,
  /** Beside a column. */
  personal: "RGPD",
  isNew: "Nouveau",
  always: "toujours",
  several: "plusieurs valeurs",
  fresh: "De nouvelles colonnes attendent votre choix",
  freshHelp: "Elles portent une donnée personnelle : elles ne sortent pas tant que vous ne les cochez pas.",
  personalOut: (count: number) =>
    count === 1 ? "1 colonne « RGPD » sort" : `${count} colonnes « RGPD » sortent`,
  personalComing: (count: number) =>
    count === 1 ? "1 colonne « RGPD » va sortir" : `${count} colonnes « RGPD » vont sortir`,
  kept: "Votre choix sera gardé dans l'historique.",
  losing: "Ne plus exposer ces données ?",
  losingHelp:
    "Les rapports qui les utilisent risquent de ne plus se mettre à jour. Ce qui a déjà été chargé ailleurs y reste.",
  lose: "Ne plus les exposer",
  cancelling: "Annuler vos changements ?",
  forget: "Annuler les changements",
  /** In the history. */
  noColumn: "aucune",
  readers: "Connexions qui lisent ces données",
  createKey: "Créer une clé d'API",
  /** `right`: its name. */
  readersHelp: (right: string) =>
    `Une clé d'API les lit si son profil d'accès a le droit « ${right} ». Elle dure un an au plus.`,
  noReader: "Aucune clé d'API ne lit ces données pour l'instant.",
  address: "Adresse à donner au logiciel",
  howTo: "Comment relier Excel ou Power BI",
  steps: [
    "Créez un profil d'accès avec le droit de lire les données pour les rapports et celui de voir les objets voulus, puis une clé d'API.",
    "Dans Excel : Données, Obtenir des données, À partir d'autres sources, Flux OData. Dans Power BI : Obtenir les données, Flux OData.",
    "Collez l'adresse ci-dessus.",
    "Choisissez l'authentification « De base ». Mettez n'importe quel nom d'utilisateur, et la clé comme mot de passe.",
    "Cochez les tables voulues : leurs liens sont déjà connus.",
  ],
  keyOf: (owner: string) => `Clé d'API de ${owner}`,
  readAt: (moment: string) => `Dernière lecture : ${moment}`,
  neverRead: "Jamais utilisée",
  until: (day: string) => `Jusqu'au ${day}`,
  endsIn: (days: number) =>
    days === 0 ? "Se termine aujourd'hui" : `Se termine dans ${plural(days, "jour", "jours")}`,
  tooLong: "Refusée : elle dure plus d'un an",
  /** When an access profile gets the right, and where a key is made. */
  longKeys: (count: number, names: string) =>
    count === 1
      ? `Cette clé dure plus d'un an : ${names}. Elle garde sa fin et ses autres droits, mais ne pourra pas lire les données pour les rapports.`
      : `Ces clés durent plus d'un an : ${names}. Elles gardent leur fin et leurs autres droits, mais ne pourront pas lire les données pour les rapports.`,
  aYear: "Ce profil d'accès lit les données pour les rapports : la clé dure un an au plus.",
  onlyYours: (objects: string) =>
    `Votre rôle ne vous montre pas toutes les fiches (${objects}) : les rapports faits avec cette clé n'auront que celles que vous voyez.`,
  /** When someone is anonymised. */
  copies: "Des copies peuvent rester ailleurs.",
  copiesHelp: (count: number, names: string) =>
    count === 1
      ? `Cette connexion lit les contacts pour des rapports : ${names}. Demandez que ses données y soient mises à jour.`
      : `Ces connexions lisent les contacts pour des rapports : ${names}. Demandez que leurs données y soient mises à jour.`,

  /** The same data, sent each night. */
  snowflake: {
    title: "Envoi vers Snowflake",
    intro: "Chaque nuit, le CRM peut envoyer ces mêmes données dans le compte Snowflake de votre entreprise. Chaque envoi remplace le précédent.",
    seenByAll: "Toutes les fiches partent, sans tenir compte des droits de chacun. C'est Snowflake qui décide ensuite qui les lit, et qui facture le calcul.",
    account: "Compte Snowflake",
    accountHelp: "Par exemple « monorg-moncompte », ou l'adresse de votre compte.",
    hour: "Chaque nuit à",
    hourHelp: (timezone: string) => `Heure de ${timezone}.`,
    names: "Noms utilisés dans Snowflake",
    username: "Utilisateur",
    role: "Rôle",
    warehouse: "Entrepôt de calcul",
    database: "Base",
    schema: "Schéma",
    toDo: "Il reste à ouvrir l'accès dans Snowflake",
    toDoHelp: "Un administrateur de Snowflake exécute ce script une seule fois, puis vous testez la connexion. Rien n'est envoyé avant.",
    script: "Script à exécuter dans Snowflake",
    scriptHelp: (role: string) =>
      `Le CRM prouve son identité avec une clé : il n'y a pas de mot de passe. Donnez le rôle ${role}_READER à qui doit lire les données. La dernière ligne vaut pour tout le compte : elle évite que les données envoyées se lisent dans l'historique des requêtes.`,
    ready: "L'envoi est en place.",
    waiting: (hour: string) => `Le premier envoi partira à ${hour}.`,
    sent: (moment: string, tables: number, rows: number) =>
      `Dernier envoi : ${moment}, ${plural(tables, "table", "tables")}, ${plural(rows, "ligne", "lignes")}.`,
    sending: "Envoi en cours…",
    failed: (moment: string) => `L'envoi du ${moment} n'a pas abouti.`,
    retry: "Les données du dernier envoi réussi restent en place. Le CRM réessaie chaque heure.",
    tried: "La connexion marche.",
    stopping: "Arrêter l'envoi vers Snowflake ?",
    stoppingHelp: "Le CRM oublie sa clé et n'envoie plus rien. Les tables déjà dans Snowflake y restent : supprimez-les là-bas si besoin.",
  },

  /** What an administrator prepares: some records of an object, and some columns. */
  prepared: {
    views: "Vues préparées",
    viewsHelp: "Une vue est une table de plus pour vos rapports : seulement certaines fiches, et certaines colonnes. Elle sort même si son objet n'est pas coché plus haut.",
    noView: "Aucune vue pour l'instant.",
    newView: "Préparer une vue",
    viewOf: (object: string, columns: number, guard: string | null) =>
      `${object} · ${guard ?? "toutes les fiches"} · ${plural(columns, "colonne", "colonnes")}`,
    broken: "À corriger",
    brokenHelp: "Quelque chose dont cette vue a besoin n'est plus là, ou son guard dépend de qui regarde. Elle peut ne plus sortir : corrigez-la.",
    viewIntro: "Une vue préparée : une table de plus pour vos rapports, avec seulement ces fiches et ces colonnes.",
    gone: "Cette vue n'existe plus",
    name: "1. Nom",
    keyHelp: "Le nom technique ne change plus ensuite.",
    keyKept: "Le nom technique ne change plus.",
    key: "Nom technique, en anglais",
    keyExample: "active_customers",
    records: "2. Quelles fiches",
    recordsHelp: "Un objet, et un guard pour filtrer. Les fiches archivées ne sortent pas.",
    object: "Objet",
    guard: "Garder seulement (guard, facultatif)",
    everything: "Toutes les fiches",
    met: (met: number, total: number) => `${plural(met, "fiche", "fiches")} sur ${number(total)}`,
    seeThem: "Les voir",
    hiddenObject: "Cet objet n'est pas exposé en entier : seules ces fiches et ces colonnes sortiront.",
    wholeObject: "Cet objet est aussi exposé en entier, avec les colonnes cochées pour lui.",
    which: "3. Quelles colonnes",
    whichHelp: "Celles de l'objet, et celles d'un objet relié quand il est seul.",
    identifier: "Identifiant",
    preview: "4. Aperçu",
    previewHelp: "Les premières lignes, comme un rapport les lira.",
    noRow: "Aucune fiche à montrer.",
    chooseFirst: "Cochez au moins une colonne.",
    empty: "Vide",
    yes: "Oui",
    no: "Non",
    losingColumns: "Retirer ces colonnes ?",
    losingColumnsHelp: "Les rapports qui les utilisent risquent de ne plus se mettre à jour.",
    withdraw: "Retirer les colonnes",
    deleting: (name: string) => `Supprimer la vue « ${name} » ?`,
    deletingHelp: "Les rapports qui l'utilisent ne se mettront plus à jour. Aucune fiche n'est supprimée.",
    askDeletion: "Supprimer la vue…",
  },
};
