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
  needsHelp: "Sie können nur die Objekte der angekreuzten Module verwenden.",
  neededBy: "Benötigt von",
  none: "Kein Modul",
  noObjectYet: "Kein Objekt",

  empty: "Dieses Modul hat noch kein Objekt.",
  emptyHelp: "Ein Objekt hat seine eigene Seite und seine eigene Liste, wie ein Konto.",

  toEdit: "Um ein Modul anzulegen oder zu ändern",
  elsewhere:
    "Ein Modul wird in einer Testumgebung angelegt und geändert und dann in die Produktion übernommen.",
  notOpen:
    "Um ein Modul anzulegen oder zu ändern, beginnen Sie zuerst, die Einstellungen dieser Umgebung zu ändern.",
};
export default modules;
