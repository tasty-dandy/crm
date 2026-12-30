/** The records that a module brings with it. */
import { plural } from "../words.ts";
import type { Texts } from "../index.ts";

const reference: Texts["reference"] = {
  structure: "Struktur",
  title: "Referenzdaten",
  one: "Referenzeintrag",
  add: "Eintrag hinzufügen",
  added: "Der Eintrag ist hinzugefügt. Er steht bereits in der Liste dieser Umgebung.",
  intro: "Diese Einträge gehören zum Modul. Sie kommen mit ihm in die Produktion.",
  empty: "Keine. Dieses Objekt kommt leer in die Produktion.",
  remove: "Aus dem Modul entfernen",
  removeTitle: (name: string) => `„${name}“ aus dem Modul entfernen?`,
  removeHelp: "Er wird nicht mehr mitgeliefert. Der Eintrag, der schon in der Produktion ist, bleibt dort.",
  removed: (name: string) => `„${name}“ gehört nicht mehr zum Modul. Der Eintrag bleibt in der Liste.`,
  elsewhere: "Referenzdaten werden in einer Testumgebung hinzugefügt und geändert und dann mit ihrem Modul in die Produktion übernommen.",

  /** In the list of the records. */
  stays: "hier angelegte oder geänderte Einträge kommen nicht in die Produktion.",
  origin: "Herkunft",
  module: "Modul",
  changedInTest: "Im Test geändert",
  test: "Test",

  /** On the page of a record. */
  deliveredBy: (module: string) => `Eintrag aus dem Modul „${module}“.`,
  changed: "Sie haben diesen Eintrag geändert.",
  changedInCopy: "Dieser Eintrag wurde hier im Test geändert.",
  ofModule: "Im Modul:",
  takeBack: "Version des Moduls übernehmen",
  notBack: "Eine neue Version des Moduls holt ihn nicht zurück.",

  /** Before a version is applied. */
  arriving: "Von den Modulen gelieferte Einträge",
  addedCount: (count: number) => plural(count, "hinzugefügt", "hinzugefügt"),
  corrected: (count: number) => plural(count, "korrigiert", "korrigiert"),
  kept: (count: number) => plural(count, "beibehalten, weil Sie ihn geändert haben", "beibehalten, weil Sie sie geändert haben"),
  others: (count: number) => `und ${plural(count, "weiterer", "weitere")}`,
  formerly: (name: string) => `vorher: ${name}`,
  testStays: (name: string) => `Die Testeinträge bleiben in „${name}“.`,
};

export default reference;
