/** Changing a view that connections read: whoever does it is told first. */
import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const readers: Texts["readers"] = {
  title: "Connections read what you are changing",
  removeColumn: (column) => `Remove the column “${column}”?`,
  read: (count, view) =>
    `${plural(count, "connection of this environment has", "connections of this environment have")} read the view “${view}” in the last 30 days.`,
  without: (connections, columns) => {
    const they = connections === 1 ? "It" : "They";
    return columns.length === 1
      ? `${they} will no longer get this column.`
      : `${they} will no longer get these columns: ${columns.join(", ")}.`;
  },
  gone: (connections) =>
    connections === 1 ? "It will no longer have access to it." : "They will no longer have access to it.",
  onlyCount: "Only how many there are is shown: neither their names nor their owners.",
  connection: "Connection",
  lastRead: "Last read",
  saveAnyway: "Save anyway",
  losses: {
    column: (name) => `Column “${name}” removed`,
    menu: "The page leaves the menu",
    list: "The list leaves the page",
    page: "The page is deleted",
    object: (name) => `The object “${name}” is removed`,
    module: (name) => `The module “${name}” is removed`,
  },
  broken: "Connections read views that change.",
  brokenHelp: "They will no longer get what is removed. Tell their owners before you apply this.",
  view: "View",
  whatChanges: "What changes",
  readBy: "Read in the last 30 days by",
  by: (count, names) =>
    names ? `${plural(count, "connection", "connections")}: ${names}` : plural(count, "connection", "connections"),
  applyAnyway: "Apply anyway",
};

export default readers;
