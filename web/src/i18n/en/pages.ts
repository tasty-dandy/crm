/** The pages that a company makes in its modules, from no record. */
import type { Texts } from "../index.ts";
import arrange from "./arrange.ts";

const pages: Texts["pages"] = {
  itsPages: "Its pages",
  none: "No page.",
  add: "New page",
  /** Beside those that the CRM supplies. */
  madeInModules: (company) => `A new page is created in a module of ${company}.`,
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
    addHere: arrange.addHere,
  },
};
export default pages;
