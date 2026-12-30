import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const objects: Texts["objects"] = {
  title: "Objects",
  module: "Module",
  itsObjects: "Its objects",
  /** Those that the tenant made. */
  ownLists: (tenant) => `Lists of ${tenant}`,
  diagramOf: (object) => `Diagram of the object ${object}`,
  diagramOfList: (list) => `Diagram of the list ${list}`,
  tableHelp: "Up and down arrows to go through its fields.",
  linkHelp: "Enter to see the link.",
  zoomIn: "Zoom in",
  zoomOut: "Zoom out",
  zoom: (percent) => `${percent}, back to normal size`,
  choose: "Choose",

  table: "Table",
  object: "Object",
  part: "Linked table",
  /** Object or linked table: what the CRM guarantees about a table. */
  standard: "Standard",
  list: "List of values",
  link: "Link",
  nativeField: "Field of the CRM",
  addedBy: (tenant) => `Field added by ${tenant}`,
  valueOf: (list) => `Value of the list ${list}`,

  /** Types of field, in a few letters. */
  kinds: {
    text: "Text",
    number: "Number",
    date: "Date",
    boolean: "Yes or no",
    choice: "Choice",
    url: "Link",
    country: "Country",
    value: "List",
    group: "Group",
  },

  general: "General",
  fields: "Fields",
  links: "Links",
  translations: "Translations",
  entry: "Entry",
  rules: "Rules",
  usage: "Use",
  itsFields: (count) => `Its fields (${count})`,
  archivedFields: "Archived fields",
  values: (count) => `Values (${count})`,
  archivedValues: "Archived values",

  key: "Key",
  history: "History",
  native: "Of the CRM",
  added: "Added",
  several: "Several",
  place: "Place",
  first: "First",
  after: (name) => `After ${name}`,
  group: "Group",
  filledOn: "Filled in on",
  chosenOn: "Chosen on",
  somewhere: "At least one record",
  nowhere: "No record",
  unused: "Not used",
  usedBy: "Used by",
  noUser: "No field",
  archivedUser: (user) => `${user} (archived)`,
  tree: "Hierarchy",
  partOf: "Part of",
  noParent: "First level",
  field: "From the field",
  to: "To",

  /** The names given here are already in lower case. */
  count: (count, one, several) => plural(count, one, several),
  per: (one) => `Per ${one}`,
  exactlyOne: (one) => `1 ${one}`,
  oneAtMost: (one) => `1 ${one} at most`,
  many: (several) => `Several ${several}`,
  /** At the ends of a link. */
  one: "1",
  manyShort: "n",
  removal: "When a value is removed",
  whenUsed: "Used",
  isArchived: "It is archived",
  whenUnused: "Not used",
  isDeleted: "It is deleted",
  open: (name) => `Open ${name}`,

  addField: "Add a field",
  newField: "New field",
  createField: "Create the field",
  fieldCreated: (name) => `The field “${name}” is created.`,
  fieldDeleted: (name) => `The field “${name}” is deleted.`,
  deleteField: "Delete the field",
  fieldUnused: "No record uses it.",
  fieldArchived: "Archived field: it no longer appears in the records, but its values are kept.",
  noField: "No field yet.",

  addValue: "Add a value",
  addValueIn: (name) => `Add in ${name}`,
  newValue: "New value",
  valueCreated: (name) => `“${name}” is added. It can now be chosen in the records.`,
  valueDeleted: (name) => `The value “${name}” is deleted.`,
  deleteValue: "Delete the value",
  valueUnused: "Nothing uses it.",
  valueArchived: "Archived value: it is no longer offered, but the records that have it keep it.",
  branchArchived:
    "Archived value: it is no longer offered, nor is what it contains. The records that have it keep it.",
  noValue: "No value yet.",
  renameHelp: "The new name appears wherever this value is used.",
  moveHelp: "What it contains moves with it.",
  keepOne: "At least one value must remain.",

  /** One of a list. */
  oneValue: "value",
  newList: "New list",
  listName: "Name of the list",
  listExample: "Example: Contact sources",
  treeHelp: "A value can be part of another.",
  answers: "Answers",
  oneAnswer: "Only one",
  severalAnswers: "Several",
  answersHelp: "“Several” lets people choose more than one value.",
  listCreated: "The field and its list are created. Now add its values.",
  /** Asked when something is created, when the company has another language. */
  englishName: "Name in English",
  englishHelp: "Used to make the key.",
  englishListName: "Name of the list in English",
  listKey: "Key of the list",
  keyHelp: "Made from the English name. It will never change.",
  topHelp: "“First level” puts it in no other.",
  atEnd: "At the end",
  addInCopy: "Add the value in a test environment, then apply it in production.",
  changeInCopy:
    "The settings of the production are locked. Change the list in a test environment, then apply it in production.",
  renameListHelp: "The records do not change.",
  listNameTaken: (name) => `“${name}” already exists: choose another name.`,
  listStays: (fields) =>
    fields === 1
      ? "The list stays as long as this field exists, even archived."
      : "The list stays as long as these fields exist, even archived.",
  deleteList: "Delete the list",
  listUnused: (values) => {
    const lost = values === 1 ? " Its value will be deleted too." : ` Its ${values} values will be deleted too.`;
    return `No field uses this list.${values > 0 ? lost : ""}`;
  },
  listDeleted: (name) => `The list “${name}” is deleted.`,
  /** After its last field is deleted. */
  listKept: (name, tenant) => `Its list “${name}” stays in “Lists of ${tenant}”.`,
  saved: "Changes saved.",
};
export default objects;
