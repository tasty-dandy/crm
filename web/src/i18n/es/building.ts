/** Building widgets in « Modules », apart from the pages they go on. */
import type { Texts } from "../index.ts";
import { number, plural } from "../words.ts";

const building: Texts["building"] = {
  title: "Widgets",
  itsWidgets: "Sus widgets",
  create: "Nuevo widget",
  toEdit: "Para crear widgets",
  intro: "Un widget muestra datos en una ficha o una página. Elija su forma, su objeto y lo que muestra.",
  chooseForm: "Elija una forma.",
  example: {
    label: "Ejemplo de widget",
    note: "Ejemplo con datos inventados. Después se eligen el objeto y lo que muestra.",
    titles: {
      button: "Solicitar una instalación",
      number: "Nuevas ventas",
      details: "En resumen",
      list: "Ventas en curso",
      table: "Ventas por seguir",
      bars: "Importe por etapa",
      timeline: "Últimas actividades",
      rail: "Progreso",
      step_times: "Tiempo por etapa",
    },
    detail: "este mes",
    labels: { customer: "Cliente", amount: "Importe", date: "Firma prevista", city: "Ciudad", step: "Etapa", average: "De media", longest: "La más larga" },
    cities: ["Sevilla", "Bilbao", "Valencia"],
    deals: ["Reforma de la sede", "Contrato anual", "Ampliación del local"],
    steps: ["Por calificar", "Propuesta", "Negociación", "Firma"],
    events: ["Llamada", "Reunión", "Propuesta enviada"],
  },
  previous: "Volver",
  objectHelp: "Todavía no elige la ficha: el mismo widget podrá servir en varias.",
  reachable: (page) => `Solo están los objetos relacionados, para: ${page}.`,
  addedBy: (tenant) => `Widget añadido por ${tenant}`,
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
  added: (name, section) => `«${name}» se ha añadido en «${section}».`,
  change: "Cambiar lo que muestra, en «Módulos»",

  /** Those of a module of the company, and what a version of it brings. */
  ofModule: (module) => `Widget del módulo «${module}»`,
  whichHelp: "Un widget se guarda en el módulo de su objeto.",
  chooseModule: "Elija un módulo.",
  changedHere: "Ha cambiado este widget.",
  takenBack: "El widget ha recuperado la versión del módulo.",
  screenOfModule: "Su disposición se entrega con el módulo. La empresa puede cambiarla después.",
  arriving: "Widgets entregados por los módulos",
  arrives: (module, count) =>
    `El módulo «${module}» llega con ${plural(count, "widget", "widgets")}.`,
  corrects: (module, count) =>
    `El módulo «${module}» corrige ${plural(count, "widget", "widgets")}.`,
  alreadyPlaced: "Ya colocado",
  toPlace: "Por colocar",
  on: (name, pages) => `${name}, en: ${pages}`,
  toPlaceHelp: "Un widget entregado nunca se coloca solo. Añádalo con «Personalizar la ficha».",
};

export default building;
