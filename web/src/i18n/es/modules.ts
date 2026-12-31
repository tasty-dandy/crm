import type { Texts } from "../index.ts";

const modules: Texts["modules"] = {
  add: "Nuevo módulo",
  create: "Crear el módulo",
  created: "El módulo se ha creado.",
  oneOf: (tenant) => `Módulo de ${tenant}`,
  testEnvironment: (name) => `Entorno de prueba «${name}»`,
  description: "Descripción",
  descriptionIn: (language) => `Descripción (${language})`,

  needs: "Necesita",
  needsHelp: "Solo podrá usar los objetos, las listas y las formas de los módulos marcados.",
  neededBy: "Lo necesitan",
  none: "Ningún módulo",
  noObjectYet: "Ningún objeto",

  empty: "Este módulo todavía no tiene ningún objeto.",
  emptyHelp: "Un objeto tiene su página y su lista, como una cuenta.",

  newObject: "Nuevo objeto",
  addObject: "Añadir un objeto",
  createObject: "Crear el objeto",
  objectCreated: "El objeto se ha creado. Solo lo ve el administrador, que puede abrirlo a los roles que elija.",
  seeRecords: "Ver las fichas",
  plural: "En plural",
  pluralIn: (language) => `${language}, en plural`,
  supplied: "Lo aporta el CRM",
  suppliedFields: "Nombre, responsable, fechas de creación y de modificación",
  functions: "Funciones",
  suppliedFunctions: "Página, lista, archivado, historial",
  listsHelp: "Las listas de este módulo y las de los módulos marcados en «Necesita».",

  toEdit: "Para crear o cambiar un módulo",
  elsewhere: "Un módulo se crea y se cambia en un entorno de prueba, y después se aplica en producción.",
  notOpen: "Para crear o cambiar un módulo, empiece a modificar los ajustes de este entorno.",
};
export default modules;
