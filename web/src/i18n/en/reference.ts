/** The records that a module brings with it. */
import { plural } from "../words.ts";
import type { Texts } from "../index.ts";

const reference: Texts["reference"] = {
  structure: "Structure",
  title: "Reference data",
  one: "Reference record",
  add: "Add a record",
  added: "The record is added. It is already in the list of this environment.",
  intro: "These records are part of the module. They arrive in production with it.",
  empty: "None. This object will arrive empty in production.",
  remove: "Remove from the module",
  removeTitle: (name: string) => `Remove “${name}” from the module?`,
  removeHelp: "It will no longer be delivered. The record already in production stays there.",
  removed: (name: string) => `“${name}” is no longer part of the module. Its record stays in the list.`,
  elsewhere: "Reference data is added and changed in a test environment, then applied in production with its module.",

  /** In the list of the records. */
  stays: "records created or changed here do not go to production.",
  origin: "Origin",
  module: "Module",
  changedInTest: "Changed in test",
  test: "Test",

  /** On the page of a record. */
  deliveredBy: (module: string) => `Record delivered by the module “${module}”.`,
  changed: "You changed this record.",
  changedInCopy: "This record was changed here, in test.",
  ofModule: "In the module:",
  takeBack: "Go back to the module's version",
  notBack: "A new version of the module does not bring it back.",

  /** Before a version is applied. */
  arriving: "Records delivered by the modules",
  addedCount: (count: number) => plural(count, "added", "added"),
  corrected: (count: number) => plural(count, "corrected", "corrected"),
  kept: (count: number) => plural(count, "kept, because you changed it", "kept, because you changed them"),
  others: (count: number) => `and ${plural(count, "other", "others")}`,
  formerly: (name: string) => `formerly ${name}`,
  testStays: (name: string) => `Test records stay in “${name}”.`,
};

export default reference;
