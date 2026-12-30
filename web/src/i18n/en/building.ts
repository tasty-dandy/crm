/** Building widgets in « Modules », apart from the pages they go on. */
import type { Texts } from "../index.ts";
import { number } from "../words.ts";

const building: Texts["building"] = {
  itsWidgets: "Its widgets",
  none: "No widget.",
  noneHelp: "Create one, then place it on a page.",
  create: "New widget",
  toEdit: "To build widgets",
  intro: "A widget shows data on a page. Choose its form, its object, then what it shows.",
  chooseForm: "Choose a form.",
  previous: "Back",
  objectHelp: "You do not choose the page yet: the same widget can be used on several.",
  reachable: (page) => `Only related objects are here, for: ${page}.`,
  addedBy: (tenant) => `Widget added by ${tenant}`,
  keepsObject: "It is placed on a page, so it keeps its object.",
  previewWith: "Preview with",
  noPreview: "The preview needs the right to build widgets.",
  placed: "Where it is placed",
  nowhere: "It is on no page.",
  submit: "Create the widget",
  created: "The widget is created. Place it with “Customise this page”.",
  createAndReturn: "Create and go back to the page",
  saveAndReturn: "Save and go back to the page",
  comeBack: (from) => `Once created, this widget will be added in “${from}”.`,
  saved: "Changes saved.",
  everywhere: (name) => `Change “${name}” everywhere?`,
  allChange: (count) => `It is on ${number(count)} pages. All of them will change:`,
  changeAll: (count) => count === 2 ? "Change both pages" : `Change the ${number(count)} pages`,
  changedBy: (name) => `${name ?? "Someone"} has just changed this widget`,
  placedOn: "These pages show it:",
  removeFirst: "Remove it from these pages first.",
  add: "Add to the page",
  added: (name, section) => `“${name}” is added in “${section}”.`,
  change: "Change what it shows, in “Modules”",
};

export default building;
