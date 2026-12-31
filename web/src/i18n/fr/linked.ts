/** The tables that the modules of a company link to objects, and their rows. */
import { plural } from "../words.ts";

export default {
  /** In the page of a record. */
  add: "Ajouter une ligne",
  adding: (table: string) => `Ajouter une ligne à « ${table} »`,
  editing: (table: string) => `Modifier une ligne de « ${table} »`,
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
  moduleHelp: "La table sera rangée dans ce module, et ira en production avec lui.",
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
};
