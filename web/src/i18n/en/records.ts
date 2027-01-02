import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const records: Texts["records"] = {
  record: "The record",
  information: "Information",
  propertiesOf: (tenant) => `${tenant} properties`,
  fieldsOf: (tenant) => `${tenant} fields`,
  noProperties: "None yet.",
  seeProperties: "See the properties",
  saveRecord: "Save the record",

  /** The person in charge. */
  noOwner: "No owner",
  accessClosed: (name) => `${name} (access closed)`,
  allOwners: "All owners",
  youByDefault: "You, by default.",

  /** Filters about the workflow of the records. */
  measured: {
    any: (what) => `${what}: any`,
    not: (what) => `${what}: no`,
    tooLong: "Too long",
  },
  sort: "Sort",
  clearFilters: "Clear the filters",
  export: {
    title: (name) => `Export “${name}”`,
    personal: (count) =>
      `${plural(count, "column is marked “GDPR”", "columns are marked “GDPR”")}. Once exported, the file no longer follows your rights.`,
    keep: (name) => `Keep “${name}”`,
    download: "Download",
    making: "Being prepared…",
    tooManyHelp: "Add a filter, or ask for an API key to read the data.",
  },
  pages: "Pages",
  page: (page, pages) => `Page ${page} of ${pages}`,
  previous: "Previous",
  next: "Next",
  refineSearch: "Refine the search to see the others.",

  asItWas: "The record as it was",
  backToToday: "Back to today",
  outOfList: "This record no longer appears in the list.",
  archiveLocked: "Archiving is restricted.",
  toArchive: "To archive or restore",

  history: "History",
  seeAtThatTime: "See the record at that time",
  /** The history of a record, with that of those that it comes from. */
  sources: {
    of: "About",
    here: "This record",
    all: "Everything",
    only: "This record only",
    which: "Which history to show",
    /** On a record that others come from: what they are follows. */
    gave: "Gave",
  },
  seeOlder: "See older changes",
  created: "created the record",
  archived: "archived the record",
  restored: "restored the record",
  anonymised: "anonymised the record",
  kept: "kept the record for longer",
  updated: "edited the record",
  otherChange: "made a change",
  byUpdate: "An update of the CRM",
  bySupport: "CRM support",
  through: (name, connection) => `${name}, via ${connection}`,
  bySystem: "The system",
  following: (person) => `Following an action by ${person}`,
  broughtBy: (name) => `From the import “${name}”`,
  empty: "empty",
  fieldChanged: "changed",
  contentChanged: "content changed",
  deletedProperty: "A property deleted since",

  changedMeanwhile: "This record changed while you were typing",
  changedBy: (people) => `${people} edited this record while you were typing`,
  changedByYouToo: "(you changed it too: what you typed will be kept)",
  nothingSaved: "What you typed is still here, nothing is saved yet.",
  mergeOne: "Take their change and keep what I typed",
  mergeSeveral: "Take their changes and keep what I typed",
  mergeFirst: "First take the changes listed at the top of the page.",

  items: (count) => plural(count, "item", "items"),
  /** What a single row of each record has: the billing address. */
  useFor: (field) => `Use for: ${field}`,
  useThisFor: (row, field) => `${row}: use for ${field}`,
  goesTo: (field) => `“${field}” goes to`,
  onlyOne: "Only one row per record: if another one has it, it loses it.",
  alwaysOne: "To remove it, tick another row.",

  staysInHistory: "It will remain visible in the history.",

  toChange: "To change",
  stillToChange: "to change",
  notOffered: "This value is no longer offered.",
  noLongerOffered: (names, count) =>
    `${names} ${count === 1 ? "is" : "are"} no longer offered.`,
  quoted: (name) => `“${name}”`,
  fieldRemoved: (name) => `The field “${name}” has just been removed. Your record is not saved.`,
  chooseAnother: "Choose another value",
  chooseAnotherFor: (name) => `Choose another value: ${name}`,
  mayStillSave: (fields, count) =>
    `You can save. ${fields} still ${count === 1 ? "has" : "have"} to be changed.`,
};
export default records;
