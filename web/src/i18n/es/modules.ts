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
  needsHelp: "Solo podrá usar los objetos de los módulos marcados.",
  neededBy: "Lo necesitan",
  none: "Ningún módulo",
  noObjectYet: "Ningún objeto",

  empty: "Este módulo todavía no tiene ningún objeto.",
  emptyHelp: "Un objeto tiene su página y su lista, como una cuenta.",

  toEdit: "Para crear o cambiar un módulo",
  elsewhere: "Un módulo se crea y se cambia en un entorno de prueba, y después se aplica en producción.",
  notOpen: "Para crear o cambiar un módulo, empiece a modificar los ajustes de este entorno.",
};
export default modules;
