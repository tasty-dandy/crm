import type { Texts } from "../index.ts";

const modules: Texts["modules"] = {
  add: "New module",
  create: "Create the module",
  created: "The module is created.",
  oneOf: (tenant) => `Module of ${tenant}`,
  testEnvironment: (name) => `Test environment “${name}”`,
  description: "Description",
  descriptionIn: (language) => `Description (${language})`,

  needs: "Needs",
  needsHelp: "You will only be able to use the objects, the lists and the forms of the ticked modules.",
  neededBy: "Needed by",
  none: "No module",
  noObjectYet: "No object",

  empty: "This module has no object yet.",
  emptyHelp: "An object has its own page and its own list, like an account.",

  newObject: "New object",
  addObject: "Add an object",
  createObject: "Create the object",
  objectCreated: "The object is created. Only the administrator sees it, and can open it to the roles they choose.",
  seeRecords: "See the records",
  plural: "Plural",
  pluralIn: (language) => `${language}, plural`,
  supplied: "Supplied by the CRM",
  suppliedFields: "Name, owner, dates of creation and of last change",
  functions: "Functions",
  suppliedFunctions: "Page, list, archiving, history",
  listsHelp: "The lists of this module, and those of the modules ticked in “Needs”.",

  toEdit: "To create or change a module",
  elsewhere: "A module is created and changed in a test environment, then applied in production.",
  notOpen: "To create or change a module, first start changing the settings of this environment.",
};
export default modules;
