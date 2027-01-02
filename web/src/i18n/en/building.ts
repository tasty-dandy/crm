/** Building widgets in « Modules », apart from the pages they go on. */
import type { Texts } from "../index.ts";
import { number, plural } from "../words.ts";

const building: Texts["building"] = {
  title: "Widgets",
  itsWidgets: "Its widgets",
  create: "New widget",
  toEdit: "To build widgets",
  intro: "A widget shows data on a page. Choose its form, its object, then what it shows.",
  chooseForm: "Choose a form.",
  example: {
    label: "Example of a widget",
    note: "An example with made-up data. You choose the object and what it shows next.",
    titles: {
      button: "Request an installation",
      number: "New deals",
      details: "At a glance",
      list: "Current deals",
      table: "Deals to follow",
      bars: "Amount by step",
      timeline: "Latest activities",
      rail: "Progress",
      step_times: "Time by step",
    },
    detail: "this month",
    labels: { customer: "Customer", amount: "Amount", date: "Expected signature", city: "City", step: "Step", average: "On average", longest: "The longest" },
    cities: ["Leeds", "Bristol", "York"],
    deals: ["Head office renovation", "Yearly contract", "Site extension"],
    steps: ["To qualify", "Proposal", "Negotiation", "Signature"],
    events: ["Call", "Meeting", "Proposal sent"],
  },
  previous: "Back",
  objectHelp: "You do not choose the page yet: the same widget can be used on several.",
  reachable: (page) => `Only related objects are here, for: ${page}.`,
  addedBy: (tenant) => `Widget added by ${tenant}`,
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
  added: (name, section) => `“${name}” is added in “${section}”.`,
  change: "Change what it shows, in “Modules”",

  /** Those of a module of the company, and what a version of it brings. */
  ofModule: (module) => `Widget of the module “${module}”`,
  whichHelp: "A widget is kept in the module of its object.",
  chooseModule: "Choose a module.",
  changedHere: "You changed this widget.",
  takenBack: "The widget is back to the module's version.",
  screenOfModule: "Its layout is delivered with the module. The company can change it afterwards.",
  arriving: "Widgets delivered by the modules",
  arrives: (module, count) =>
    `The module “${module}” arrives with ${plural(count, "widget", "widgets")}.`,
  corrects: (module, count) =>
    `The module “${module}” corrects ${plural(count, "widget", "widgets")}.`,
  alreadyPlaced: "Already placed",
  toPlace: "To be placed",
  on: (name, pages) => `${name}, on: ${pages}`,
  toPlaceHelp: "A delivered widget never places itself. Add it with “Customise this page”.",
};

export default building;
