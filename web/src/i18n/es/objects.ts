import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const objects: Texts["objects"] = {
  title: "Objetos",
  module: "Módulo",
  itsObjects: "Sus objetos",
  /** Those that the tenant made. */
  ownLists: (tenant) => `Listas de ${tenant}`,
  diagramOf: (object) => `Diagrama del objeto ${object}`,
  diagramOfList: (list) => `Diagrama de la lista ${list}`,
  tableHelp: "Flechas arriba y abajo para recorrer sus campos.",
  linkHelp: "Intro para ver el vínculo.",
  zoomIn: "Ampliar",
  zoomOut: "Reducir",
  zoom: (percent) => `${percent}, volver al tamaño normal`,
  choose: "Elegir",

  table: "Tabla",
  object: "Objeto",
  part: "Tabla vinculada",
  /** Object or linked table: what the CRM guarantees about a table. */
  standard: "Estándar",
  list: "Lista de valores",
  link: "Vínculo",
  nativeField: "Campo del CRM",
  addedBy: (tenant) => `Campo añadido por ${tenant}`,
  valueOf: (list) => `Valor de la lista ${list}`,

  /** Types of field, in a few letters. */
  kinds: {
    text: "Texto",
    number: "Número",
    date: "Fecha",
    boolean: "Sí o no",
    choice: "Opción",
    url: "Enlace",
    country: "País",
    value: "Lista",
    group: "Grupo",
  },

  general: "General",
  fields: "Campos",
  links: "Vínculos",
  translations: "Traducciones",
  entry: "Entrada",
  rules: "Reglas",
  usage: "Uso",
  itsFields: (count) => `Sus campos (${count})`,
  archivedFields: "Campos archivados",
  values: (count) => `Valores (${count})`,
  archivedValues: "Valores archivados",

  key: "Clave",
  history: "Historial",
  native: "Del CRM",
  added: "Añadidos",
  several: "Varios",
  place: "Posición",
  first: "En primer lugar",
  after: (name) => `Después de ${name}`,
  group: "Grupo",
  filledOn: "Rellenado en",
  chosenOn: "Elegido en",
  somewhere: "Al menos una ficha",
  nowhere: "Ninguna ficha",
  unused: "Sin usar",
  usedBy: "La usa",
  noUser: "Ningún campo",
  archivedUser: (user) => `${user} (archivado)`,
  tree: "Jerarquía",
  partOf: "Forma parte de",
  noParent: "Primer nivel",
  field: "Desde el campo",
  to: "Hacia",

  /** The names given here are already in lower case. */
  count: (count, one, several) => plural(count, one, several),
  per: (one) => `Por ${one}`,
  exactlyOne: (one) => `1 ${one}`,
  oneAtMost: (one) => `1 ${one} como máximo`,
  many: (several) => `Sin límite de ${several}`,
  /** At the ends of a link. */
  one: "1",
  manyShort: "n",
  removal: "Si se retira un valor",
  whenUsed: "Usado",
  isArchived: "Se archiva",
  whenUnused: "Sin usar",
  isDeleted: "Se elimina",
  open: (name) => `Abrir ${name}`,

  addField: "Añadir un campo",
  newField: "Nuevo campo",
  createField: "Crear el campo",
  fieldCreated: (name) => `El campo «${name}» se ha creado.`,
  fieldDeleted: (name) => `El campo «${name}» se ha eliminado.`,
  deleteField: "Eliminar el campo",
  fieldUnused: "Ninguna ficha lo usa.",
  fieldArchived: "Campo archivado: ya no aparece en las fichas, pero sus valores se conservan.",
  noField: "Ningún campo por ahora.",

  addValue: "Añadir un valor",
  addValueIn: (name) => `Añadir en ${name}`,
  newValue: "Nuevo valor",
  valueCreated: (name) => `«${name}» se ha añadido. Ya se puede elegir en las fichas.`,
  valueDeleted: (name) => `El valor «${name}» se ha eliminado.`,
  deleteValue: "Eliminar el valor",
  valueUnused: "Nada lo usa.",
  valueArchived: "Valor archivado: ya no se ofrece, pero las fichas que lo tienen lo conservan.",
  branchArchived:
    "Valor archivado: ya no se ofrece, ni tampoco lo que contiene. Las fichas que lo tienen lo conservan.",
  noValue: "Ningún valor por ahora.",
  renameHelp: "El nuevo nombre aparece en todos los sitios donde se usa este valor.",
  moveHelp: "Lo que contiene lo sigue.",
  keepOne: "Debe quedar al menos un valor.",

  /** One of a list. */
  oneValue: "valor",
  newList: "Nueva lista",
  listName: "Nombre de la lista",
  listExample: "Ejemplo: Orígenes del contacto",
  treeHelp: "Un valor puede formar parte de otro.",
  answers: "Respuestas",
  oneAnswer: "Una sola",
  severalAnswers: "Varias",
  answersHelp: "«Varias» permite elegir varios valores.",
  listCreated: "El campo y su lista se han creado. Añada ahora sus valores.",
  /** Asked when something is created, when the company has another language. */
  englishName: "Nombre en inglés",
  englishHelp: "Sirve para crear la clave.",
  englishListName: "Nombre de la lista en inglés",
  listKey: "Clave de la lista",
  keyHelp: "Creada a partir del nombre en inglés. Ya no cambiará.",
  topHelp: "«Primer nivel» no lo pone en ningún otro.",
  atEnd: "Al final",
  addInCopy: "Añada el valor en un entorno de prueba y aplíquelo después en producción.",
  changeInCopy:
    "Los ajustes de producción están bloqueados. Cambie la lista en un entorno de prueba y aplíquela después en producción.",
  renameListHelp: "Las fichas no cambian.",
  listNameTaken: (name) => `«${name}» ya existe: elija otro nombre.`,
  listStays: (fields) =>
    fields === 1
      ? "La lista se conserva mientras exista este campo, aunque esté archivado."
      : "La lista se conserva mientras existan estos campos, aunque estén archivados.",
  deleteList: "Eliminar la lista",
  listUnused: (values) => {
    const lost = values === 1 ? " Su valor también se eliminará." : ` Sus ${values} valores también se eliminarán.`;
    return `Ningún campo usa esta lista.${values > 0 ? lost : ""}`;
  },
  listDeleted: (name) => `La lista «${name}» se ha eliminado.`,
  /** After its last field is deleted. */
  listKept: (name, tenant) => `Su lista «${name}» sigue en «Listas de ${tenant}».`,
  saved: "Cambios guardados.",
};
export default objects;
