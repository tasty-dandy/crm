/** Changing a view that connections read: whoever does it is told first. */
import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const readers: Texts["readers"] = {
  title: "Hay conexiones que leen lo que está cambiando",
  removeColumn: (column) => `¿Quitar la columna «${column}»?`,
  read: (count, view) =>
    `${plural(count, "conexión de este entorno ha leído", "conexiones de este entorno han leído")} la vista «${view}» en los últimos 30 días.`,
  without: (connections, columns) => {
    const they = connections === 1 ? "Ya no recibirá" : "Ya no recibirán";
    return columns.length === 1 ? `${they} esta columna.` : `${they} estas columnas: ${columns.join(", ")}.`;
  },
  gone: (connections) =>
    connections === 1 ? "Ya no tendrá acceso a ella." : "Ya no tendrán acceso a ella.",
  onlyCount: "Solo se muestra cuántas son: ni sus nombres ni sus propietarios.",
  connection: "Conexión",
  lastRead: "Última lectura",
  saveAnyway: "Guardar de todos modos",
  losses: {
    column: (name) => `Columna «${name}» quitada`,
    menu: "La página sale del menú",
    list: "La lista sale de la página",
    page: "La página se elimina",
    object: (name) => `El objeto «${name}» se retira`,
    module: (name) => `El módulo «${name}» se retira`,
  },
  broken: "Hay conexiones que leen vistas que cambian.",
  brokenHelp: "Ya no recibirán lo que se quita. Avise a sus propietarios antes de aplicar.",
  view: "Vista",
  whatChanges: "Qué cambia",
  readBy: "Leída en los últimos 30 días por",
  by: (count, names) =>
    names ? `${plural(count, "conexión", "conexiones")}: ${names}` : plural(count, "conexión", "conexiones"),
  applyAnyway: "Aplicar de todos modos",
};

export default readers;
