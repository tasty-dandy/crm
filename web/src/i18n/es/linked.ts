/** The tables that the modules of a company link to objects, and their rows. */
import type fr from "../fr/linked.ts";
import { plural } from "../words.ts";

const linked: typeof fr = {
  /** In the page of a record. */
  add: "Añadir una línea",
  adding: (table) => `Añadir una línea a «${table}»`,
  save: "Guardar la línea",
  empty: "Ninguna línea. Añada la primera.",
  noField: "Esta tabla todavía no tiene campos.",
  seeFields: "Ver sus campos",
  /** One with no value. */
  emptyRow: "Línea vacía",
  removeThis: (row) => `Retirar la línea «${row}»`,
  removing: (table) => `¿Retirar una línea de «${table}»?`,
  remove: "Retirar la línea",

  /** In the history, after the name of who did it. */
  did: {
    added: (table) => `ha añadido una línea a «${table}»`,
    changed: (table) => `ha modificado una línea de «${table}»`,
    removed: (table) => `ha retirado una línea de «${table}»`,
  },
  /** The same among other changes. */
  told: {
    added: (table) => `${table}, línea añadida`,
    changed: (table) => `${table}, línea modificada`,
    removed: (table) => `${table}, línea retirada`,
  },
  /** Where a record is no longer as its module has it. */
  otherRows: "otras líneas",

  /** In the settings. */
  addTable: "Añadir una tabla vinculada",
  newTable: "Nueva tabla vinculada",
  createTable: "Crear la tabla",
  created: "La tabla se ha creado. Ahora añada sus campos.",
  suppliedFields: (one) => `El vínculo con la ficha (${one})`,
  suppliedHistory: (one) => `En el de la ficha (${one})`,
  noModule: (block) =>
    `La tabla debe guardarse en uno de sus módulos, y ninguno ha marcado «${block}» en «Necesita».`,
  yourModules: "Sus módulos",
  uses: "Lo que utiliza de ellos",
  nothing: "Nada",
  byTable: (table) => `Tabla vinculada «${table}»`,
  byField: (field, object) => `Campo «${field}» (${object})`,

  /** What a record brings with it. */
  tables: "Tablas vinculadas",
  row: (index) => `Línea ${index}`,
  rows: (count) => plural(count, "línea", "líneas"),

  /** What only some records of an object have. */
  noLonger: "Ya no se aplica",
  /** Seen, and only changed by others. */
  readOnly: "Solo lectura",
  /** Required, and whoever made the record could not fill it in. */
  toComplete: (specialization, fields, count) =>
    `${specialization}: ${fields} ${count > 1 ? "están" : "está"} por completar.`,
  followsAgain: "¿Seguir de nuevo los derechos de la ficha?",
  followAnyway: "Seguir la ficha",
  noFieldYet: "Todavía no hay campos.",
  specialization: "Especialización",
  newSpecialization: "Nueva especialización",
  createSpecialization: "Crear la especialización",
  specializationCreated: "La especialización se ha creado. Ahora añada sus campos.",
  specializationOf: (object) => `Especialización de «${object}»`,
  /** On the line that leads to it. `guard`: what a record has to meet. */
  onlyIf: (guard) => `si «${guard}»`,
  dashed: "Línea discontinua: la especialización solo existe para algunas fichas.",
  everyRecord: "Todas las fichas",
  everyRow: "Todas las líneas",
  /** « 42 tickets sur 310. » */
  activeFor: (records, total) => `${records} de ${total}.`,
  changingGuard: (guard) => `¿Cambiar el guard «${guard}»?`,
  /** `records`: « 10 tickets ». `one`: there is only one. */
  leaving: (records, name, one) =>
    `${records} ya no ${one ? "tendrá" : "tendrán"} «${name}». Lo que ya está rellenado se conserva.`,
  noModuleForIt: (block) =>
    `La especialización debe guardarse en uno de sus módulos, y ninguno ha marcado «${block}» en «Necesita».`,
  noSuppliedField: "Ninguno: usted los añade",
};
export default linked;
