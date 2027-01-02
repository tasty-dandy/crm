/** The rules that refuse the same record twice, and the archived records like a new one. */
import { number, plural } from "../words.ts";

export default {
  /** Group of the rules in the grid of an object. */
  title: "Duplicados",
  kind: (table: string) => `Regla de duplicados de «${table}»`,
  add: "Nueva regla de duplicados",
  create: "Crear la regla",
  created: (name: string) => `La regla «${name}» está creada.`,
  delete: "Eliminar la regla",
  deleted: (name: string) => `La regla «${name}» está eliminada.`,
  deleting: "Los duplicados volverán a ser posibles. Ninguna ficha cambia.",
  together: "Campos comparados a la vez",
  togetherHelp: "Un campo vacío nunca se compara.",
  /** Name of each line, from 1. */
  field: (index: number) => `Campo ${index}`,
  addField: "Añadir un campo",
  removeField: "Quitar este campo",
  comparison: "Comparación",
  ifDuplicate: "Si es un duplicado",
  refused: "La ficha se rechaza",
  /** Of a rule about the rows of a linked table. */
  shared: "Dos fichas ya no podrán compartir el mismo valor.",
  sharedEmail: "Dos contactos ya no podrán compartir un correo, como contacto@empresa.es.",
  /** What the rule finds among the records there are. */
  today: "Hoy",
  found: "Duplicados",
  chooseFirst: "Elija primero los campos.",
  none: (records: number) => `Ningún duplicado en ${plural(records, "ficha", "fichas")}.`,
  some: (count: number) => `${plural(count, "ficha está duplicada", "fichas están duplicadas")}.`,
  correct: "Corríjalas primero. El mismo control se hace antes de pasar a producción.",
  /** Above what goes to the production. */
  correctThere: "Corríjalas primero en producción.",
  /** After the names of the others. */
  hidden: (count: number) => `${plural(count, "ficha", "fichas")} que usted no ve`,
  more: "Solo se muestran las primeras.",
  open: "Abrir esta ficha",
  /** A new record is the same as one that was archived. */
  archived: "Ya existe una ficha archivada",
  /** After its name. */
  archivedOn: (day: string, by: string | null) => `archivada el ${day}${by ? ` por ${by}` : ""}`,
  same: (fields: string) => `Mismo valor: ${fields}`,
  which: "¿Cuál?",
  anyway: "Crear de todos modos",
  copy: "Copiar sus datos",
  restore: "Restaurarla",
  anywayHelp: "Una ficha nueva, sin relación con la antigua.",
  copyHelp: "Lo que ha escrito se completa con sus datos. Usted comprueba y guarda una ficha nueva.",
  restoreHelp: "La ficha antigua vuelve, con su historial. Lo que ha escrito se abandona.",
  abandon: "¿Restaurar la ficha antigua?",
  abandonHelp: "Lo que ha escrito aquí se perderá.",
  copied: (name: string) => `Completado con «${name}». Compruebe y guarde: se creará una ficha nueva.`,
  along: (what: string) => `También se copiará: ${what}.`,
  leftOut: (what: string) => `No copiado, porque esta opción ya no existe: ${what}.`,
  notRestored: "Esta ficha no se puede restaurar.",
  /** In a history, before the name of the record. */
  twin: "Ficha archivada idéntica",
  /** A field of a rule can also be only alike: then the rule tells people, and refuses nothing. */
  alike: {
    warned: "Se avisa",
    warnedHelp: "Un parecido puede equivocarse: nunca rechaza nada.",
    /** What the rule finds among the records there are. */
    found: "Parecidos",
    some: (count: number, more: boolean, records: number) => `${plural(count, "parecido", "parecidos")}${more ? " o más" : ""} en ${plural(records, "ficha", "fichas")}.`,
    none: (records: number) => `Ningún parecido en ${plural(records, "ficha", "fichas")}.`,
    among: (count: number) => `Aquí solo se miran las últimas ${number(count)} fichas. La regla vale para todas.`,
    record: "Ficha",
    looksLike: "Se parece a",
    /** Before a record that looks like others is saved. */
    title: (several: boolean): string => (several ? "Algunas fichas se parecen a la suya" : "Una ficha se parece a la suya"),
    help: "¿Es la misma? Todavía no se ha guardado nada.",
    archived: "archivada",
    open: "Abrir",
    openBeside: (name: string) => `Abrir «${name}» en una pestaña nueva`,
    back: "Volver a lo que he escrito",
    save: "Guardar de todos modos",
    /** In a history, before the name of the record. */
    made: "Ficha parecida",
  },
};
