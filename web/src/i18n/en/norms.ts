import type { Texts } from "../index.ts";

const norms: Texts["norms"] = {
  title: "Formats",
  intro: "A format tells what a text must look like, such as a contract number.",
  norm: "Format",
  none: "None",
  ofCrm: "Of the CRM",
  ofTenant: (tenant) => `Of ${tenant}`,
  oneOf: (tenant) => `Format of ${tenant}`,

  rule: "Rule",
  pattern: "Regex",
  patternHelp: "The whole value must match it.",
  sharedHelp: "Changing the rule applies to every field that uses it.",
  example: "Correct example",
  exampleIs: (example) => `Example: ${example}`,
  message: "Message",
  messageHelp: "Shown when the value is refused.",
  messageTranslations: "Translations are optional.",
  messageIn: (language) => `Message (${language})`,

  try: "Try",
  value: "A value",
  accepted: "✓ Accepted",
  refused: "✕ Refused",

  add: "New format",
  create: "Create the format",
  created: (name) => `The format “${name}” is created and chosen. Now save the field.`,
  createdAlone: (name) => `The format “${name}” is created. Choose it in a “Text” field.`,
  delete: "Delete the format",
  deleted: (name) => `The format “${name}” is deleted.`,
  unused: "No field uses it.",
  stays: (fields) =>
    fields === 1
      ? "The format stays as long as this field exists, even archived."
      : "The format stays as long as these fields exist, even archived.",
  nameTaken: (name) => `“${name}” already exists: choose another name.`,
  changeInCopy:
    "The settings of the production are locked. Change the format in a test environment, then apply it in production.",

  minimum: "Minimum",
  maximum: "Maximum",
  emptyLimit: "Empty: no limit.",
  notBefore: "Not before",
  notAfter: "Not after",
  noLimit: "No limit",
  entryDay: "The day of entry",
  fixedDate: "A fixed date",
  firstDay: "First day",
  lastDay: "Last day",

  off: (records, count, partial, norm) =>
    `${partial ? "At least " : ""}${records} ${count === 1 ? "does" : "do"} not respect ${norm ? "this format" : "these limits"}. Nothing is blocked: only a value that someone changes is checked.`,
  see: (count, several) => (count === 1 ? "See the record" : `See these ${several}`),
  listed: (field) => `Not compliant: ${field}`,
  seeAll: "See all",
};
export default norms;
