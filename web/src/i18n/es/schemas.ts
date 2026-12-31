import type { Texts } from "../index.ts";

const schemas: Texts["schemas"] = {
  toEdit: "Para modificar las propiedades",
  types: {
    text: "Texto",
    number: "Número",
    date: "Fecha",
    boolean: "Sí o no",
    list: "Lista de valores",
    link: "Enlace a un objeto",
    object: "Grupo de campos",
  },

  groupDeletedToo: "También se eliminarán los campos de este grupo.",

  example: "Ejemplo: Facturación",
  typeHelp: "El tipo puede cambiar mientras ninguna ficha tenga un valor en este campo.",
  typeInUse: "Hay fichas que ya tienen un valor en este campo: su tipo ya no puede cambiar.",
  groupExample:
    "Ejemplo: sedes, con una ciudad y una superficie. Elegirá sus campos a continuación.",
  repeatable: "Repetible en una ficha",
  several: "Varios valores posibles",

  addTo: (name) => `Añadir: ${name}`,
  addRow: "Añadir una línea",
  addValue: "Añadir un valor",
  emptyList: "Lista todavía vacía",

  /** Lists of types, such as those of the addresses. */
  deletedType: "Tipo eliminado",
};
export default schemas;
