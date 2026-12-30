/** The records that a module brings with it. */
import { plural } from "../words.ts";
import type { Texts } from "../index.ts";

const reference: Texts["reference"] = {
  structure: "Estructura",
  title: "Datos de referencia",
  one: "Dato de referencia",
  add: "Añadir un dato",
  added: "El dato se ha añadido. Su ficha ya está en la lista de este entorno.",
  intro: "Estas fichas forman parte del módulo. Llegan a producción con él.",
  empty: "Ninguno. Este objeto llegará vacío a producción.",
  remove: "Quitar del módulo",
  removeTitle: (name: string) => `¿Quitar «${name}» del módulo?`,
  removeHelp: "Ya no se entregará. La ficha que ya está en producción se queda allí.",
  removed: (name: string) => `«${name}» ya no forma parte del módulo. Su ficha sigue en la lista.`,
  elsewhere: "Un dato de referencia se añade y se cambia en un entorno de prueba, y después se aplica en producción con su módulo.",

  /** In the list of the records. */
  stays: "las fichas creadas o modificadas aquí no pasan a producción.",
  origin: "Origen",
  module: "Módulo",
  changedInTest: "Modificada en prueba",
  test: "Prueba",

  /** On the page of a record. */
  deliveredBy: (module: string) => `Ficha entregada por el módulo «${module}».`,
  changed: "Ha cambiado esta ficha.",
  changedInCopy: "Esta ficha se ha cambiado aquí, en prueba.",
  ofModule: "En el módulo:",
  takeBack: "Recuperar la versión del módulo",
  notBack: "Una nueva versión del módulo no la hace volver.",

  /** Before a version is applied. */
  arriving: "Fichas entregadas por los módulos",
  addedCount: (count: number) => plural(count, "añadida", "añadidas"),
  corrected: (count: number) => plural(count, "corregida", "corregidas"),
  kept: (count: number) => plural(count, "conservada, porque usted la ha cambiado", "conservadas, porque usted las ha cambiado"),
  others: (count: number) => `y ${plural(count, "más", "más")}`,
  formerly: (name: string) => `antes: ${name}`,
  testStays: (name: string) => `Las fichas de prueba se quedan en «${name}».`,
};

export default reference;
