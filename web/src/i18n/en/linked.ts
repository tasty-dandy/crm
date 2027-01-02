/** The tables that the modules of a company link to objects, and their rows. */
import type fr from "../fr/linked.ts";
import { plural } from "../words.ts";

const linked: typeof fr = {
  /** In the page of a record. */
  add: "Add a line",
  adding: (table) => `Add a line to “${table}”`,
  save: "Save the line",
  empty: "No line. Add the first one.",
  noField: "This table has no field yet.",
  seeFields: "See its fields",
  /** One with no value. */
  emptyRow: "Empty line",
  removeThis: (row) => `Remove the line “${row}”`,
  removing: (table) => `Remove a line of “${table}”?`,
  remove: "Remove the line",

  /** In the history, after the name of who did it. */
  did: {
    added: (table) => `added a line to “${table}”`,
    changed: (table) => `edited a line of “${table}”`,
    removed: (table) => `removed a line of “${table}”`,
  },
  /** The same among other changes. */
  told: {
    added: (table) => `${table}, line added`,
    changed: (table) => `${table}, line edited`,
    removed: (table) => `${table}, line removed`,
  },
  /** Where a record is no longer as its module has it. */
  otherRows: "other lines",

  /** In the settings. */
  addTable: "Add a linked table",
  newTable: "New linked table",
  createTable: "Create the table",
  created: "The table is created. Now add its fields.",
  suppliedFields: (one) => `The link to the record (${one})`,
  suppliedHistory: (one) => `In that of the record (${one})`,
  noModule: (block) =>
    `The table must be kept in one of your modules, and none has ticked “${block}” in “Needs”.`,
  yourModules: "Your modules",
  uses: "What it uses of them",
  nothing: "Nothing",
  byTable: (table) => `Linked table “${table}”`,
  byField: (field, object) => `Field “${field}” (${object})`,

  /** What a record brings with it. */
  tables: "Linked tables",
  row: (index) => `Line ${index}`,
  rows: (count) => plural(count, "line", "lines"),

  /** What only some records of an object have. */
  noLonger: "No longer applies",
  /** Seen, and only changed by others. */
  readOnly: "Read only",
  /** Required, and whoever made the record could not fill it in. */
  toComplete: (specialization, fields, count) =>
    `${specialization}: ${fields} ${count > 1 ? "are" : "is"} still to be filled in.`,
  followsAgain: "Follow the rights of the record again?",
  followAnyway: "Follow the record",
  noFieldYet: "No field yet.",
  specialization: "Specialization",
  newSpecialization: "New specialization",
  createSpecialization: "Create the specialization",
  specializationCreated: "The specialization is created. Now add its fields.",
  specializationOf: (object) => `Specialization of “${object}”`,
  /** On the line that leads to it. `guard`: what a record has to meet. */
  onlyIf: (guard) => `if “${guard}”`,
  dashed: "Dashed line: the specialization only exists for some records.",
  everyRecord: "All records",
  everyRow: "All the rows",
  /** « 42 tickets sur 310. » */
  activeFor: (records, total) => `${records} out of ${total}.`,
  changingGuard: (guard) => `Change the guard “${guard}”?`,
  /** `records`: « 10 tickets ». `one`: there is only one. */
  leaving: (records, name) =>
    `${records} will no longer have “${name}”. What is already filled in is kept.`,
  noModuleForIt: (block) =>
    `The specialization must be kept in one of your modules, and none has ticked “${block}” in “Needs”.`,
  noSuppliedField: "None: you add them",
};
export default linked;
