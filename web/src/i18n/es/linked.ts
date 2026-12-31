/** The tables that the modules of a company link to objects, and their rows. */
import type fr from "../fr/linked.ts";
import { plural } from "../words.ts";

const linked: typeof fr = {
  /** In the page of a record. */
  add: "Añadir una línea",
  adding: (table) => `Añadir una línea a «${table}»`,
  editing: (table) => `Modificar una línea de «${table}»`,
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
  moduleHelp: "La tabla se guardará en este módulo e irá a producción con él.",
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
};
export default linked;
