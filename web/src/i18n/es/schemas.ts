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
  format: "Formato",
  formats: {
    single_line: "Una línea",
    multiline: "Varias líneas",
    mermaid: "Diagrama Mermaid",
  },
  formatHelp: {
    single_line: "Un campo de una sola línea.",
    multiline: "Un campo grande, a todo el ancho.",
    mermaid: "Se escribe el texto del diagrama y el diagrama aparece debajo, a todo el ancho.",
  },
  diagram: "Diagrama",
  diagramOf: (name: string) => `Diagrama: ${name}`,
  diagramExample: "Ejemplo: flowchart LR y, en otra línea, A[Presupuesto] --> B[Pedido]",
  /** `line`: where to look, if it is known. */
  notDrawn: (line: number | null): string =>
    line === null ? "No se puede dibujar este diagrama." : `No se puede dibujar este diagrama: compruebe la línea ${line}.`,
  keptAnyway: "El texto se guardará tal cual.",

  groupDeletedToo: "También se eliminarán los campos de este grupo.",

  example: "Ejemplo: Facturación",
  typeHelp: "El tipo puede cambiar mientras ninguna ficha tenga un valor en este campo.",
  typeInUse: "Hay fichas que ya tienen un valor en este campo: su tipo ya no puede cambiar.",
  groupExample:
    "Ejemplo: sedes, con una ciudad y una superficie. Elegirá sus campos a continuación.",
  repeatable: "Repetible en una ficha",
  several: "Varios valores posibles",
  personal: "Dato personal (RGPD)",
  personalHelp:
    "Permite reconocer a alguien. En la ficha de un contacto, el valor se vacía cuando se anonimiza a la persona.",
  personalGroup: "Sí, como el grupo que contiene este campo.",
  /** In a diagram. */
  personalShort: "RGPD",

  addTo: (name) => `Añadir: ${name}`,
  addRow: "Añadir una línea",
  addValue: "Añadir un valor",
  emptyList: "Lista todavía vacía",

  /** Lists of types, such as those of the addresses. */
  deletedType: "Tipo eliminado",
};
export default schemas;
