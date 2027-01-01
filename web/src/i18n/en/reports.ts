import type { Texts } from "../index.ts";
import arrange from "./arrange.ts";
import pages from "./pages.ts";

const reports: Texts["reports"] = {
  title: "Reports",
  customize: "Customise",
  create: "Create a report",
  createHelp:
    "A report shows the records that meet a guard, with the columns that you choose.",
  none: "No report yet",
  noneHelp: "An administrator creates them for the whole company.",
  noneForYou: "No report is offered to you: they are about records that you cannot see.",
  unknown: "This report does not exist, or you may not see it.",
  guard: (guard) => `Guard: ${guard}`,
  all: "No guard: all the records",
  allowed: "that you may see",
  empty: "No record to show",
  emptyHelp: "No record that you may see meets this guard:",
  emptyAll: "You may not see any of these records yet, or there are none.",
  sortBy: (column) => `Sort by “${column}”`,
  seenBy: "Everyone. A report is only offered to those who may see its records.",

  arrange: {
    ...pages.arrange,
    asItCame: "No report has been placed yet.",
    noLongerAsItCame: "Reports have been placed.",
    emptySection: "Add a report with “+”: each table placed here is one.",
    noneSet: "No table goes here yet. Create one with “New widget”.",
    refused: "Are not tables",
    refusals: {
      ...arrange.refusals,
      report: "A report is a table. Change its form to “Table”.",
    },
  },
};
export default reports;
