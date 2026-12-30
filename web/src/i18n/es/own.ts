import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const own: Texts["own"] = {
  kind: {
    edit: "Modificar la ficha",
    toEdit: "Para crear o modificar estas fichas",
    archived: "Ficha archivada.",
    nowArchived: "La ficha está ahora archivada.",
    nowRestored: "La ficha se ha restaurado.",
    unknown: "Ficha no encontrada",
    unknownHelp: "Compruebe la dirección o busque la ficha en la lista.",
  },
  list: {
    search: "Buscar un nombre",
    create: "Nueva ficha",
    noneArchived: "Ninguna ficha archivada",
    seeArchived: "Ver las fichas archivadas",
    seeAll: "Volver a la lista",
    welcome: "Todavía no hay ninguna ficha",
    welcomeHelp: "Cree la primera. Basta con un nombre.",
    noMatch: "Ninguna ficha coincide",
    noMatchHelp: "Pruebe con otro nombre o con menos filtros.",
    count: (count) => plural(count, "ficha", "fichas"),
  },
  archivedOf: (title) => `${title}: fichas archivadas`,
  createdAt: "Creada el",
  updatedAt: "Modificada el",
  sorts: {
    name: "Nombre, de la A a la Z",
    nameBackwards: "Nombre, de la Z a la A",
    lastCreated: "Las últimas creadas",
    firstCreated: "Las primeras creadas",
    lastUpdated: "Las últimas modificadas",
  },

  create: "Crear la ficha",
  toCreate: "Para crear una ficha",
  askedForEach: (tenant) => `${tenant} lo pide para cada ficha.`,
  restLater: "El resto se completa después, desde la ficha.",
};
export default own;
