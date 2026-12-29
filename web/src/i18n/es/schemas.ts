import type { Texts } from "../index.ts";

const schemas: Texts["schemas"] = {
  toEdit: "Para modificar las propiedades",
  types: {
    text: "Texto",
    number: "Número",
    date: "Fecha",
    boolean: "Sí o no",
    choice: "Opción de una lista",
    object: "Grupo de campos",
  },

  groupDeletedToo: "También se eliminarán los campos de este grupo.",

  possibleChoices: "Opciones posibles",
  choice: (position) => `Opción ${position}`,
  addChoice: "Añadir una opción",
  removeChoice: (position) => `Quitar la opción ${position}`,

  example: "Ejemplo: Facturación",
  typeHelp: "Después ya no se podrá cambiar el tipo.",
  groupExample:
    "Ejemplo: sedes, con una ciudad y una superficie. Elegirá sus campos a continuación.",
  repeatable: "Repetible en una ficha",
  several: "Varios valores posibles",

  addTo: (name) => `Añadir: ${name}`,
  addRow: "Añadir una línea",
  addValue: "Añadir un valor",

  /** Lists of types, such as those of the addresses. */
  deletedType: "Tipo eliminado",
};
export default schemas;
