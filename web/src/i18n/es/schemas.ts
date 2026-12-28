import type { Texts } from "../index.ts";

const schemas: Texts["schemas"] = {
  properties: "Propiedades",
  propertiesHelp: (tenant) =>
    `Los campos que ${tenant} añade a las fichas. Aparecen en ellas en este orden.`,
  toEdit: "Para modificar las propiedades",
  table: "Tabla que personalizar",
  alreadyThere: (columns) => `Campos ya presentes: ${columns}.`,
  types: {
    text: "Texto",
    number: "Número",
    date: "Fecha",
    boolean: "Sí o no",
    choice: "Opción de una lista",
    object: "Grupo de campos",
  },
  choices: (names) => `Opciones: ${names}`,
  group: (fields) => `Grupo: ${fields}`,
  repeatedGroup: (fields) => `Grupo repetible: ${fields}`,
  noField: "ningún campo",
  severalValues: (type) => `${type} (varios valores)`,
  andRequired: ", obligatorio",

  none: "Ninguna propiedad por ahora",
  noneHelp: "Añada la primera: bastan un nombre y un tipo.",
  actions: "Acciones",
  fieldsOf: (name) => `Campos de ${name}`,
  chooseFields: "Elegir sus campos",
  archived: "Propiedades archivadas",
  archivedHelp: "Ya no aparecen en las fichas. Sus valores se conservan.",
  unused: "Ninguna ficha la usa.",
  groupDeletedToo: "También se eliminarán los campos de este grupo.",
  deleteProperty: "Eliminar la propiedad",
  typeIsFixed: (type) => `Tipo: ${type}. Ya no se puede cambiar.`,

  possibleChoices: "Opciones posibles",
  choice: (position) => `Opción ${position}`,
  addChoice: "Añadir una opción",
  removeChoice: (position) => `Quitar la opción ${position}`,

  add: "Añadir una propiedad",
  addThis: "Añadir la propiedad",
  example: "Ejemplo: Facturación",
  typeHelp: "Después ya no se podrá cambiar el tipo.",
  groupExample:
    "Ejemplo: sedes, con una ciudad y una superficie. Elegirá sus campos a continuación.",
  repeatable: "Repetible en una ficha",
  several: "Varios valores posibles",
  groupHelp: "Los campos de este grupo.",
  repeatedGroupHelp:
    "Los campos de este grupo, que se rellenan para cada línea añadida en una ficha.",

  addTo: (name) => `Añadir: ${name}`,
  addRow: "Añadir una línea",
  addValue: "Añadir un valor",

  /** Lists of types, such as those of the addresses. */
  keepOneType: "Debe quedar al menos un tipo.",
  archivedTypes: "Tipos archivados",
  archivedTypesHelp: "Las fichas que los usan los conservan.",
  newType: "Nuevo tipo",
  addType: "Añadir el tipo",
  typeNameHelp: "El nuevo nombre aparece en todos los sitios donde se usa este tipo.",
  unusedType: "Nada lo usa.",
  deleteType: "Eliminar el tipo",
  deletedType: "Tipo eliminado",
};
export default schemas;
