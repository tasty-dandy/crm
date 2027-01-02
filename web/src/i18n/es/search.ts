/** The search of the whole CRM. */
import { number, plural } from "../words.ts";
import type { Texts } from "../index.ts";

const search: Texts["search"] = {
  open: "Buscar",
  title: "Buscar en el CRM",
  placeholder: "Buscar una ficha o una pantalla",
  close: "Cerrar la búsqueda",
  all: "Todo",
  screen: "Pantalla",
  screens: "Pantallas",
  filters: "Tipos de resultados",
  results: "Resultados",
  /** Only said to who hears the page. */
  count: (count) => (count === 0 ? "Ningún resultado" : plural(count, "resultado", "resultados")),
  recent: "Abiertas recientemente",
  /** Nothing was opened yet, and nothing is typed. */
  start: "Escriba un nombre, un correo electrónico o un número.",
  none: (text) => `Nada coincide con «${text}».`,
  noneHelp: "Revise la ortografía o pruebe con menos palabras.",
  /** No field was chosen in the company. */
  unset: "Todavía no se puede encontrar ninguna ficha.",
  unsetHelp: "Un administrador debe marcar campos en Módulos. Las pantallas ya se pueden encontrar.",
  partial: "La búsqueda aún se está preparando: pueden faltar resultados.",
  range: (from, to, total) =>
    `${number(from)} a ${number(to)} de ${number(total)}`,
  pages: "Páginas de resultados",
  page: (page) => `Página ${number(page)}`,
  previous: "Página anterior",
  next: "Página siguiente",
  preview: "Vista previa",
  changed: "Modificada",
  openRecord: "Abrir la ficha",
  openScreen: "Abrir la pantalla",
  /** As written on the keyboard. */
  enter: "Intro",
  escape: "Esc",
  keys: {
    choose: "elegir, la vista previa sigue",
    pageUp: "Pág ↑",
    pageDown: "Pág ↓",
    turn: "cambiar de página",
    open: "abrir",
    close: "cerrar",
  },
};
export default search;
