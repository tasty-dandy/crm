import type { Texts } from "../index.ts";

/** What the external contracts are for, common to the company. */
const texts: Texts["categories"] = {
  title: "Service categories",
  one: "Category",
  intro: "A category says what an external contract is for, such as “SMS service”. All the modules of the company share the same list.",
  none: "No category",
  create: "New service category",
  submit: "Create the category",
  renaming: (name: string) => `Rename “${name}”`,
  keyHelp: "Made from the name in English. It never changes.",
  choose: "Category (optional)",
  without: "No category",
  missing: "Not in the list?",
  actions: "Actions",
  noContract: "None",
  delete: "Delete the category",
  unused: "No contract is in it.",
};

export default texts;
