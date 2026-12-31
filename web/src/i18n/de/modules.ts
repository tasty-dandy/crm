import type { Texts } from "../index.ts";

const modules: Texts["modules"] = {
  add: "Neues Modul",
  create: "Modul anlegen",
  created: "Das Modul ist angelegt.",
  oneOf: (tenant) => `Modul von ${tenant}`,
  testEnvironment: (name) => `Testumgebung „${name}“`,
  description: "Beschreibung",
  descriptionIn: (language) => `Beschreibung (${language})`,

  needs: "Benötigt",
  needsHelp: "Sie können nur die Objekte, Listen und Formen der angekreuzten Module verwenden.",
  neededBy: "Benötigt von",
  none: "Kein Modul",
  noObjectYet: "Kein Objekt",

  empty: "Dieses Modul hat noch kein Objekt.",
  emptyHelp: "Ein Objekt hat seine eigene Seite und seine eigene Liste, wie eine Firma.",

  newObject: "Neues Objekt",
  addObject: "Objekt hinzufügen",
  createObject: "Objekt anlegen",
  objectCreated: "Das Objekt ist angelegt. Nur der Administrator sieht es und kann es für ausgewählte Rollen freigeben.",
  seeRecords: "Einträge ansehen",
  plural: "Im Plural",
  pluralIn: (language) => `${language}, im Plural`,
  supplied: "Vom CRM bereitgestellt",
  suppliedFields: "Name, Verantwortlich, Erstellungs- und Änderungsdatum",
  functions: "Funktionen",
  suppliedFunctions: "Seite, Liste, Archivierung, Verlauf",
  listsHelp: "Die Listen dieses Moduls und die der unter „Benötigt“ angekreuzten Module.",

  toEdit: "Um ein Modul anzulegen oder zu ändern",
  elsewhere:
    "Ein Modul wird in einer Testumgebung angelegt und geändert und dann in die Produktion übernommen.",
  notOpen:
    "Um ein Modul anzulegen oder zu ändern, beginnen Sie zuerst, die Einstellungen dieser Umgebung zu ändern.",
};
export default modules;
