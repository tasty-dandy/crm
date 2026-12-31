/** The forms that a tenant writes in a module, in TypeScript. */
import type { Texts } from "../index.ts";
import { enumeration, number } from "../words.ts";

const forms: Texts["forms"] = {
  itsForms: "Its forms, with code",
  none: "No form.",
  create: "New form",
  kind: (module) =>
    `Form of the module “${module}”`,
  toEdit: "To write forms",
  intro: "A form draws a widget with its own code, in a separate frame.",
  code: (name) =>
    `Code of ${name}`,
  files: "Files",
  drop: "Add a file",
  dropHelp: "A .ts, .js or .mjs file written elsewhere. A library goes next to the code: nothing comes from the internet.",
  notCode: (names) =>
    `Not a .ts, .js or .mjs file: ${names}.`,
  replace: (name) =>
    `Replace the code of “${name}”?`,
  replaceHelp: "There is code already. If it is replaced, what is not saved is lost.",
  replaceConfirm: "Replace the code",
  beside: (name) =>
    `Add “${name}” next to it`,
  besideHelp: (name) =>
    `Next to it, the code uses it with import … from "./${name}".`,
  line: (line, text) =>
    `Line ${number(line)}: ${text}`,
  preview: "Preview with real data of the test environment",
  previewObject: "Records shown",
  toFill: "A required place has nothing to show with this object: choose another one.",
  changeCode:
    "Changing the code means making a new version of the module, in a test environment.",
  places: "Its places",
  place: (name) =>
    `Place “${name}”`,
  newPlace: "New place",
  addPlace: "Add a place",
  placeKey: "Name in the code",
  placeType: "Receives",
  types: {
    text: "Text",
    number: "Number",
    date: "Date",
    boolean: "Yes or no",
  },
  required: "Required",
  removePlace: "Remove this place",
  rights: "What it may do",
  rightNames: {
    open: "Open a record",
    create: "Create a record",
    position: "Read the location of the device",
  },
  never: "Always forbidden: going on the internet, reading the rest of the page, using your session.",
  submit: "Create the form",
  created: "The form is created. It is in the “Form” list of widgets.",
  saved: "Changes saved.",
  toFix: "Correct what is in red.",
  delete: "Delete the form",
  unused: "No widget uses it.",
  concerned: "Some widgets are concerned",
  concernedHelp: "What they showed in a place that is removed or changed goes away. A new required place is still to be filled in.",
  saveAnyway: "Save anyway",
  changedBy: (name) =>
    `${name ?? "Someone"} has just changed this form`,
  stuck: "This widget is not responding.",
  failed: "This widget ran into an error.",
  unknownPlace: (place, places) =>
    `The place “${place}” does not exist. ${places.length > 1 ? "The places are" : "The place is"} ${enumeration(places.map((one) => `“${one}”`))}.`,
  drawsNothing: "The code gives no drawing to “widget”.",
  refused: (action) =>
    `Action refused: ${action}. Tick it in “What it may do” if the form needs it.`,
  allowed: (action) =>
    `Action allowed: ${action}. The preview stays on this page.`,
  noPosition: "The location of the device is not available.",
  contains: (module) =>
    `The module “${module}” contains code.`,
  containsHelp: "It only runs in production if you accept it, and as long as nobody changes it.",
  can: "It may:",
  canNothing: "It only shows its data.",
  seeCode: "See the code",
  seeChanges: "See what changes",
  hideCode: "Hide the code",
  asksMore: (actions) =>
    `New: it also asks to ${actions}.`,
  accept: "I accept this code and what it may do",
  toAccept: "Accept each code before putting it into production.",
  unchangedLines: (count) =>
    `${count} unchanged lines`,
  removed: (name) =>
    `File removed: ${name}`,
};

export default forms;
