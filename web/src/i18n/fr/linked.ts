/** The tables that the modules of a company link to objects, and their rows. */
import { plural } from "../words.ts";

export default {
  /** In the page of a record. */
  add: "Ajouter une ligne",
  adding: (table: string) => `Ajouter une ligne à « ${table} »`,
  save: "Enregistrer la ligne",
  empty: "Aucune ligne. Ajoutez la première.",
  noField: "Cette table n'a pas encore de champ.",
  seeFields: "Voir ses champs",
  /** One with no value. */
  emptyRow: "Ligne vide",
  removeThis: (row: string) => `Retirer la ligne « ${row} »`,
  removing: (table: string) => `Retirer une ligne de « ${table} » ?`,
  remove: "Retirer la ligne",

  /** In the history, after the name of who did it. */
  did: {
    added: (table: string) => `a ajouté une ligne à « ${table} »`,
    changed: (table: string) => `a modifié une ligne de « ${table} »`,
    removed: (table: string) => `a retiré une ligne de « ${table} »`,
  },
  /** The same among other changes. */
  told: {
    added: (table: string) => `${table}, ligne ajoutée`,
    changed: (table: string) => `${table}, ligne modifiée`,
    removed: (table: string) => `${table}, ligne retirée`,
  },
  /** Where a record is no longer as its module has it. */
  otherRows: "d'autres lignes",

  /** In the settings. */
  addTable: "Ajouter une table liée",
  newTable: "Nouvelle table liée",
  createTable: "Créer la table",
  created: "La table est créée. Ajoutez maintenant ses champs.",
  suppliedFields: (one: string) => `Le lien vers la fiche (${one})`,
  suppliedHistory: (one: string) => `Dans celui de la fiche (${one})`,
  noModule: (block: string) =>
    `La table doit être rangée dans un de vos modules, et aucun n'a coché « ${block} » dans « A besoin de ».`,
  yourModules: "Vos modules",
  uses: "Ce qu'il en utilise",
  nothing: "Rien",
  byTable: (table: string) => `Table liée « ${table} »`,
  byField: (field: string, object: string) => `Champ « ${field} » (${object})`,

  /** What a record brings with it. */
  tables: "Tables liées",
  row: (index: number) => `Ligne ${index}`,
  rows: (count: number) => plural(count, "ligne", "lignes"),

  /** What only some records of an object have. */
  noLonger: "Ne s'applique plus",
  /** Seen, and only changed by others. */
  readOnly: "Lecture seule",
  /** Required, and whoever made the record could not fill it in. */
  toComplete: (specialization: string, fields: string, count: number) =>
    `${specialization} : ${fields} ${count > 1 ? "sont" : "est"} à compléter.`,
  followsAgain: "Suivre de nouveau les droits de la fiche ?",
  followAnyway: "Suivre la fiche",
  noFieldYet: "Pas encore de champ.",
  specialization: "Spécialisation",
  newSpecialization: "Nouvelle spécialisation",
  createSpecialization: "Créer la spécialisation",
  specializationCreated: "La spécialisation est créée. Ajoutez maintenant ses champs.",
  specializationOf: (object: string) => `Spécialisation de « ${object} »`,
  /** On the line that leads to it. `guard`: what a record has to meet. */
  onlyIf: (guard: string) => `si « ${guard} »`,
  dashed: "Trait pointillé : la spécialisation existe seulement pour certaines fiches.",
  everyRecord: "Toutes les fiches",
  everyRow: "Toutes les lignes",
  /** « 42 tickets sur 310. » */
  activeFor: (records: string, total: string) => `${records} sur ${total}.`,
  changingGuard: (guard: string) => `Changer le guard « ${guard} » ?`,
  /** `records`: « 10 tickets ». `one`: there is only one. */
  leaving: (records: string, name: string, one: boolean) =>
    `${records} ${one ? "n'aura" : "n'auront"} plus « ${name} ». Ce qui est déjà rempli est gardé.`,
  noModuleForIt: (block: string) =>
    `La spécialisation doit être rangée dans un de vos modules, et aucun n'a coché « ${block} » dans « A besoin de ».`,
  noSuppliedField: "Aucun : c'est vous qui les ajoutez",
};
