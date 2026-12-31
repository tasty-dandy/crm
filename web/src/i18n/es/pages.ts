/** The pages that a company makes in its modules, from no record. */
import type { Texts } from "../index.ts";
import { number } from "../words.ts";

const pages: Texts["pages"] = {
  itsPages: "Sus páginas",
  none: "Ninguna página.",
  add: "Nueva página",
  /** Beside those that the CRM supplies. */
  madeInModules: (company) => `Una página nueva se crea en un módulo de ${company}.`,
  create: "Crear la página",
  created: "La página se ha creado. Añada una sección y luego widgets.",
  intro: "Una página reúne widgets. Después la compone y elige quién la ve.",
  atFirst: "Al principio, solo el administrador la ve.",
  inModule: (module) => `Módulo «${module}»`,
  of: (module) => `Página del módulo «${module}»`,
  titled: (name) => `Página «${name}»`,
  see: "Ver la página",
  compose: "Componer la página",
  menu: "Menú de la izquierda",
  inMenu: "Aparecer en él",
  follows: "Situada después de",
  last: "Al final",
  seenBy: "Quién la ve",
  seenByHelp: "Cada uno solo ve las fichas a las que tiene derecho.",
  administrator: "Ve todas las páginas.",
  member: "Este rol no cambia nunca.",
  which: "Cuáles",
  everyRecord: "Todas: esta página no parte de una ficha.",
  empty: "Esta página está vacía.",
  nothingForYou: "No tiene acceso a ninguno de los datos de esta página.",
  elsewhere:
    "Una página se compone en un entorno de prueba y luego se aplica en producción con su módulo.",
  notOpened: "Su rol no da acceso a esta página.",
  delete: "Eliminar la página",
  deleted: (name) => `La página «${name}» se ha eliminado.`,
  deleteInMenu: (roles, count) =>
    count > 1 ? `Sale del menú de los roles ${roles}.` : `Sale del menú del rol ${roles}.`,
  deleteHidden: (roles, count) =>
    count > 1 ? `Los roles ${roles} ya no la verán.` : `El rol ${roles} ya no la verá.`,
  widgetsStay: "Sus widgets quedan en el módulo.",
  createAndReturn: "Crear y volver a la página",
  saveAndReturn: "Guardar y volver a la página",

  arrange: {
    leavingLoses: "Se perderán sus cambios en la página.",
    changedBy: (name) => `${name ?? "Alguien"} acaba de cambiar esta página`,
    nameHelp: "El nombre no se ve en la página.",
    directly: "Directamente en la página",
    emptySection: "Sección vacía: no se ve en la página.",
    emptyTab: "Pestaña vacía: no se ve en la página.",
    movedOnScreen: (name, place, count) =>
      `«${name}»: lugar ${number(place)} de ${number(count)} en la página.`,
    removingHelp: (names, count) =>
      count > 1
        ? `${names} salen de esta página. Quedan en «Añadir un widget».`
        : `${names} sale de esta página. Queda en «Añadir un widget».`,
    noneSet:
      "Todavía no hay ningún widget que vaya aquí. Solo se proponen los de este módulo y los de los módulos marcados en «Necesita».",
    addHere: "Añadir a la página",
  },
};
export default pages;
