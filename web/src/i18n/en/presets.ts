/** Values to start with, that the profiles give to people. */
import type { Texts } from "../index.ts";
import { number, plural } from "../words.ts";

const presets: Texts["presets"] = {
  title: "Presets",
  one: "Preset",
  intro: "A preset fills in fields when something is created. A profile then tells who can use it.",
  create: "New preset",
  submit: "Create the preset",
  delete: "Delete the preset",
  name: "Name of the preset",
  example: "Example: France",
  none: "No preset",
  toEdit: "To change the presets",
  object: "Applies to",
  objectFixed: "Does not change once the preset is created.",
  objectHelp: "You will then choose the fields to fill in.",
  fields: "Fields filled in",
  fieldsHelp: "Add a field, then tell how to fill it in.",
  noFields: "No field yet.",
  addField: "Add a field",
  /** How a field is filled. */
  mode: "Filled with",
  modes: { constant: "Constant", copy: "Copy from a source" },
  source: "Source",
  sources: {
    "company.country": "Reference country of the company",
    "company.name": "Name of the company",
  },
  value: "Value",
  profiles: (count) => (count ? plural(count, "profile", "profiles") : "No profile"),
  deletion: (count) =>
    count === 0
      ? "No profile uses it."
      : count === 1
        ? "One profile uses it, and will no longer offer it."
        : `${number(count)} profiles use it, and will no longer offer it.`,
  /** In a profile. */
  ofProfile: "Tick those that these people can choose when they create something.",
  noneYet: "There is no preset yet.",
  build: "Build a preset",
  byDefault: "Applied by default",
  without: "No preset",
  /** Where something is created. */
  chooseHelp: "Changing it keeps what you typed.",
};
export default presets;
