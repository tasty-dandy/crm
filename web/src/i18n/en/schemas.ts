import type { Texts } from "../index.ts";

const schemas: Texts["schemas"] = {
  properties: "Properties",
  propertiesHelp: (tenant) =>
    `The fields that ${tenant} adds to the records. They appear there in this order.`,
  toEdit: "To edit properties",
  table: "Table to customise",
  alreadyThere: (columns) => `Fields already there: ${columns}.`,
  types: {
    text: "Text",
    number: "Number",
    date: "Date",
    boolean: "Yes or no",
    choice: "Choice from a list",
    object: "Group of fields",
  },
  choices: (names) => `Choice: ${names}`,
  group: (fields) => `Group: ${fields}`,
  repeatedGroup: (fields) => `Repeatable group: ${fields}`,
  noField: "no field",
  severalValues: (type) => `${type} (several values)`,
  andRequired: ", required",

  none: "No properties yet",
  noneHelp: "Add the first one: a name and a type are enough.",
  actions: "Actions",
  fieldsOf: (name) => `Fields of ${name}`,
  chooseFields: "Choose its fields",
  archived: "Archived properties",
  archivedHelp: "They no longer appear in the records. Their values are kept.",
  unused: "No record uses it.",
  groupDeletedToo: "The fields of this group will be deleted too.",
  deleteProperty: "Delete the property",
  typeIsFixed: (type) => `Type: ${type}. It can no longer change.`,

  possibleChoices: "Possible choices",
  choice: (position) => `Choice ${position}`,
  addChoice: "Add a choice",
  removeChoice: (position) => `Remove choice ${position}`,

  add: "Add a property",
  addThis: "Add the property",
  example: "Example: Revenue",
  typeHelp: "The type cannot be changed afterwards.",
  groupExample: "Example: sites, with a city and a floor area. You will choose its fields next.",
  repeatable: "Repeatable in a record",
  several: "Several values possible",
  groupHelp: "The fields of this group.",
  repeatedGroupHelp: "The fields of this group, to fill in for each row added to a record.",

  addTo: (name) => `Add: ${name}`,
  addRow: "Add a row",
  addValue: "Add a value",

  /** Lists of types, such as those of the addresses. */
  keepOneType: "At least one type must remain.",
  archivedTypes: "Archived types",
  archivedTypesHelp: "The records that use them keep them.",
  newType: "New type",
  addType: "Add the type",
  typeNameHelp: "The new name appears wherever this type is used.",
  unusedType: "Nothing uses it.",
  deleteType: "Delete the type",
  deletedType: "Deleted type",
};
export default schemas;
