import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const records: Texts["records"] = {
  record: "La ficha",
  information: "Información",
  propertiesOf: (tenant) => `Propiedades de ${tenant}`,
  fieldsOf: (tenant) => `Campos de ${tenant}`,
  noProperties: "Ninguna por ahora.",
  seeProperties: "Ver las propiedades",
  saveRecord: "Guardar la ficha",

  /** The person in charge. */
  noOwner: "Sin responsable",
  accessClosed: (name) => `${name} (acceso cerrado)`,
  allOwners: "Todos los responsables",
  youByDefault: "Usted, por defecto.",

  /** Filters about the workflow of the records. */
  measured: {
    any: (what) => `${what}: cualquiera`,
    not: (what) => `${what}: no`,
    tooLong: "Demasiado tiempo",
  },
  sort: "Ordenar",
  clearFilters: "Borrar los filtros",
  export: {
    title: (name) => `Exportar «${name}»`,
    personal: (count) =>
      `${plural(count, "columna está marcada «RGPD»", "columnas están marcadas «RGPD»")}. Una vez exportado, el archivo ya no sigue sus derechos.`,
    keep: (name) => `Conservar «${name}»`,
    download: "Descargar",
    making: "Preparando…",
    tooManyHelp: "Añada un filtro, o pida una clave de API para leer los datos.",
  },
  pages: "Páginas",
  page: (page, pages) => `Página ${page} de ${pages}`,
  previous: "Anterior",
  next: "Siguiente",
  refineSearch: "Precise la búsqueda para ver los demás.",

  asItWas: "La ficha tal como era",
  backToToday: "Volver a hoy",
  outOfList: "Esta ficha ya no aparece en la lista.",
  archiveLocked: "Archivado restringido.",
  toArchive: "Para archivar o restaurar",

  history: "Historial",
  seeAtThatTime: "Ver la ficha en ese momento",
  /** The history of a record, with that of those that it comes from. */
  sources: {
    of: "Sobre",
    here: "Esta ficha",
    all: "Todo",
    only: "Solo esta ficha",
    which: "Qué historial mostrar",
    /** On a record that others come from: what they are follows. */
    gave: "Ha dado",
  },
  seeOlder: "Ver cambios más antiguos",
  created: "ha creado la ficha",
  archived: "ha archivado la ficha",
  restored: "ha restaurado la ficha",
  anonymised: "ha anonimizado la ficha",
  kept: "ha conservado la ficha más tiempo",
  updated: "ha modificado la ficha",
  otherChange: "ha hecho un cambio",
  byUpdate: "Una actualización del CRM",
  bySupport: "El soporte del CRM",
  through: (name, connection) => `${name}, mediante ${connection}`,
  bySystem: "El sistema",
  following: (person) => `Tras una acción de ${person}`,
  broughtBy: (name) => `De la importación «${name}»`,
  empty: "vacío",
  fieldChanged: "modificado",
  contentChanged: "contenido modificado",
  deletedProperty: "Una propiedad eliminada después",

  changedMeanwhile: "Esta ficha ha cambiado mientras usted escribía",
  changedBy: (people, several) =>
    `${people} ${several ? "han" : "ha"} modificado esta ficha mientras usted escribía`,
  changedByYouToo: "(usted también lo ha cambiado: se conservará lo que ha escrito)",
  nothingSaved: "Lo que ha escrito se conserva; todavía no se ha guardado nada.",
  mergeOne: "Tomar su cambio y conservar lo que he escrito",
  mergeSeveral: "Tomar sus cambios y conservar lo que he escrito",
  mergeFirst: "Tome primero los cambios indicados al principio de la página.",

  items: (count) => plural(count, "elemento", "elementos"),
  /** What a single row of each record has: the billing address. */
  useFor: (field) => `Usar para: ${field}`,
  useThisFor: (row, field) => `${row}: usar para ${field}`,
  goesTo: (field) => `«${field}» pasa a`,
  onlyOne: "Una sola línea por ficha: si otra la tiene, la pierde.",
  alwaysOne: "Para quitarla, marque otra línea.",

  staysInHistory: "Seguirá visible en el historial.",

  toChange: "Por cambiar",
  stillToChange: "por cambiar",
  notOffered: "Este valor ya no se ofrece.",
  noLongerOffered: (names, count) =>
    `${names} ya no se ${count === 1 ? "ofrece" : "ofrecen"}.`,
  quoted: (name) => `«${name}»`,
  fieldRemoved: (name) => `El campo «${name}» se acaba de retirar. Su ficha no está guardada.`,
  chooseAnother: "Elegir otro valor",
  chooseAnotherFor: (name) => `Elegir otro valor: ${name}`,
  mayStillSave: (fields, count) =>
    `Puede guardar. ${count === 1 ? "Queda" : "Quedan"} por cambiar: ${fields}.`,
};
export default records;
