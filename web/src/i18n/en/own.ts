import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const own: Texts["own"] = {
  kind: {
    edit: "Edit the record",
    toEdit: "To create or edit these records",
    archived: "Archived record.",
    nowArchived: "The record is now archived.",
    nowRestored: "The record is restored.",
    unknown: "Record not found",
    unknownHelp: "Check the address, or look for the record in the list.",
  },
  list: {
    search: "Search for a name",
    create: "New record",
    noneArchived: "No archived record",
    seeArchived: "See archived records",
    seeAll: "Back to the list",
    welcome: "No record yet",
    welcomeHelp: "Create the first one. A name is enough.",
    noMatch: "No matching record",
    noMatchHelp: "Try another name, or fewer filters.",
    count: (count) => plural(count, "record", "records"),
  },
  archivedOf: (title) => `${title}: archived records`,
  createdAt: "Created on",
  updatedAt: "Changed on",
  sorts: {
    name: "Name, A to Z",
    nameBackwards: "Name, Z to A",
    lastCreated: "Last created first",
    firstCreated: "First created first",
    lastUpdated: "Last changed first",
  },

  create: "Create the record",
  toCreate: "To create a record",
  askedForEach: (tenant) => `${tenant} asks for it for every record.`,
  restLater: "The rest is filled in later, from the record.",
};
export default own;
