/** The pages that a company makes in its modules, from no record. */
import type { Texts } from "../index.ts";
import arrange from "./arrange.ts";

const pages: Texts["pages"] = {
  title: "Pages",
  add: "New page",
  /** Beside those that the CRM supplies. */
  create: "Create the page",
  created: "The page is created. Add a section, then widgets.",
  intro: "A page brings widgets together. You then arrange it, and choose who sees it.",
  atFirst: "At first, only the administrator sees it.",
  inModule: (module) => `Module “${module}”`,
  of: (module) => `Page of the module “${module}”`,
  titled: (name) => `Page “${name}”`,
  see: "See the page",
  compose: "Arrange the page",
  menu: "Left menu",
  inMenu: "Shown there",
  follows: "Placed after",
  last: "At the end",
  kinds: {
    widgets: "Widgets",
    list: "A list of records",
    title: "Nothing: a title in the menu",
  },
  /** The page of the records of an object. */
  ofRecord: (name) => `“${name}” record`,
  titleShort: "title",
  addTitle: "New menu title",
  createTitle: "Create the title",
  list: "List",
  listDetail: "Search, sorting, filters and new record",
  listOf: (records) => `The list “${records}”`,
  listHelp:
    "Records can be searched, sorted, filtered and created there. People only see those that they have access to.",
  /** What a list on a page shows of each record. */
  columns: "Columns",
  columnsHelp:
    "“Name” stays first: it opens the record. “All” also shows fields added later. This choice is only for this page.",
  whichColumns: "Show",
  columnChoices: { all: "All", chosen: "A selection" },
  afterName: "After “Name”",
  addColumn: "Add a column",
  titleHelp: "A title groups other pages under it, in the menu. It does not open.",
  titleOf: (module) => `Menu title, module “${module}”`,
  createdTitle: "The title is created. To put a page under it, open the page and choose “Placed under”.",
  under: "Placed under",
  underHelp: "An entry of the menu, or a title. A title is made from “New page”.",
  firstLevel: "Nothing: on the first level",
  holds: "Other pages are placed under this one: it stays on the first level.",
  back: "Back",
  link: "Link",
  linkTo: "Link to a page",
  linkedTo: (page) => `Link to “${page}”`,
  target: "Page opened",
  chooseTarget: "Choose a page.",
  linkText: "Text of the link",
  linkTextHelp: "Empty: the name of the page.",
  goneTarget: "This page no longer exists.",
  deleteTitle: "Delete the title",
  titleGoes: "The pages placed under it go back to the first level of the menu.",
  seenBy: "Who sees it",
  seenByHelp: "People only see the records that they have access to.",
  administrator: "They see every page.",
  member: "This role never changes.",
  which: "Which ones",
  everyRecord: "All of them: this page does not start from a record.",
  empty: "This page is empty.",
  nothingForYou: "You do not have access to any of the data on this page.",
  elsewhere:
    "A page is arranged in a test environment, then applied in production with its module.",
  notOpened: "Your role does not give access to this page.",
  delete: "Delete the page",
  deleted: (name) => `The page “${name}” is deleted.`,
  deleteInMenu: (roles, count) =>
    count > 1 ? `It leaves the menu of the roles ${roles}.` : `It leaves the menu of the role ${roles}.`,
  deleteHidden: (roles, count) =>
    count > 1 ? `The roles ${roles} will no longer see it.` : `The role ${roles} will no longer see it.`,
  widgetsStay: "Its widgets stay in the module.",
  createAndReturn: "Create and go back to the page",
  saveAndReturn: "Save and go back to the page",

  arrange: {
    leavingLoses: arrange.leavingLoses,
    changedBy: arrange.changedBy,
    nameHelp: arrange.nameHelp,
    directly: arrange.directly,
    emptySection: arrange.emptySection,
    emptyTab: arrange.emptyTab,
    movedOnScreen: arrange.movedOnScreen,
    removingHelp: arrange.removingHelp,
    noneSet:
      "No widget goes here yet. Only those of this module, and of the modules ticked in “Needs”, are offered.",
    refused: "Do not go on this page",
    refusals: {
      ...arrange.refusals,
      single:
        "It shows a single record, and this page shows all of them. Change its form, to “List” for example, or place it on the page of the record.",
    },
    addHere: arrange.addHere,
  },
};
export default pages;
