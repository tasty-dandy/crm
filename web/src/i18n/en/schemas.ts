import type { Texts } from "../index.ts";

const schemas: Texts["schemas"] = {
  toEdit: "To edit properties",
  types: {
    text: "Text",
    number: "Number",
    date: "Date",
    boolean: "Yes or no",
    list: "List of values",
    link: "Link to an object",
    object: "Group of fields",
  },

  groupDeletedToo: "The fields of this group will be deleted too.",

  example: "Example: Revenue",
  typeHelp: "The type can change as long as no record has a value for this field.",
  typeInUse: "Some records already have a value for this field: its type cannot change any more.",
  groupExample: "Example: sites, with a city and a floor area. You will choose its fields next.",
  repeatable: "Repeatable in a record",
  several: "Several values possible",

  addTo: (name) => `Add: ${name}`,
  addRow: "Add a row",
  addValue: "Add a value",
  emptyList: "Empty list for now",

  /** Lists of types, such as those of the addresses. */
  deletedType: "Deleted type",
};
export default schemas;
