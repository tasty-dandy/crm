/** Building widgets in « Modules », apart from the pages they go on. */
import type { Texts } from "../index.ts";
import { number } from "../words.ts";

const building: Texts["building"] = {
  itsWidgets: "Sus widgets",
  none: "Ningún widget.",
  noneHelp: "Cree uno y colóquelo en una ficha.",
  create: "Nuevo widget",
  toEdit: "Para crear widgets",
  intro: "Un widget muestra datos en una ficha. Elija su forma, su objeto y lo que muestra.",
  chooseForm: "Elija una forma.",
  previous: "Volver",
  objectHelp: "Todavía no elige la ficha: el mismo widget podrá servir en varias.",
  reachable: (page) => `Solo están los objetos relacionados, para: ${page}.`,
  addedBy: (tenant) => `Widget añadido por ${tenant}`,
  keepsObject: "Está colocado en una ficha: conserva su objeto.",
  previewWith: "Vista previa con",
  noPreview: "La vista previa requiere el derecho de crear widgets.",
  placed: "Dónde está colocado",
  nowhere: "No está en ninguna ficha.",
  submit: "Crear el widget",
  created: "El widget se ha creado. Colóquelo con «Personalizar la ficha».",
  createAndReturn: "Crear y volver a la ficha",
  saveAndReturn: "Guardar y volver a la ficha",
  comeBack: (from) => `Una vez creado, este widget se añadirá en «${from}».`,
  saved: "Cambios guardados.",
  everywhere: (name) => `¿Cambiar «${name}» en todas partes?`,
  allChange: (count) => `Está en ${number(count)} fichas. Todas cambiarán:`,
  changeAll: (count) =>
    count === 2 ? "Cambiar las dos fichas" : `Cambiar las ${number(count)} fichas`,
  changedBy: (name) => `${name ?? "Alguien"} acaba de cambiar este widget`,
  placedOn: "Estas fichas lo muestran:",
  removeFirst: "Quítelo primero de estas fichas.",
  add: "Añadir a la ficha",
  added: (name, section) => `«${name}» se ha añadido en «${section}».`,
  change: "Cambiar lo que muestra, en «Módulos»",
};

export default building;
