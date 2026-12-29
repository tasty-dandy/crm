import type { Texts } from "../index.ts";

const schemas: Texts["schemas"] = {
  toEdit: "To edit properties",
  types: {
    text: "Text",
    number: "Number",
    date: "Date",
    boolean: "Yes or no",
    choice: "Choice from a list",
    object: "Group of fields",
  },

  groupDeletedToo: "The fields of this group will be deleted too.",

  possibleChoices: "Possible choices",
  choice: (position) => `Choice ${position}`,
  addChoice: "Add a choice",
  removeChoice: (position) => `Remove choice ${position}`,

  example: "Example: Revenue",
  typeHelp: "The type cannot be changed afterwards.",
  groupExample: "Example: sites, with a city and a floor area. You will choose its fields next.",
  repeatable: "Repeatable in a record",
  several: "Several values possible",

  addTo: (name) => `Add: ${name}`,
  addRow: "Add a row",
  addValue: "Add a value",

  /** Lists of types, such as those of the addresses. */
  deletedType: "Deleted type",
};
export default schemas;
