/** What people may do in a company, and how to choose it. */
import type { Texts } from "../index.ts";
import { number, plural } from "../words.ts";

const roles: Texts["roles"] = {
  title: "Roles",
  intro: (tenant) =>
    `What everyone can do in ${tenant}. Choose a person's role under “Members”.`,
  create: "Create a role",
  example: "Example: Sales",
  allows: "What it allows",
  /** What is done with the records of a type, after its name and at the top of a column. */
  read: "see",
  write: "create and edit",
  archive: "archive",
  everything: "everything",
  nothing: "Allows nothing yet.",
  always: "Always there",
  people: (count) =>
    count ? plural(count, "person", "people") : "Nobody",
  appliesTo: (count) =>
    count === 1
      ? "Your changes will apply at once to the person who has this role."
      : `Your changes will apply at once to the ${number(count)} people who have this role.`,
  submit: "Create the role",
  askDeletion: "Delete the role…",
  delete: "Delete the role",
  /** The next role is chosen just below. */
  successor: (count) =>
    count === 1
      ? "The person who has this role will move to"
      : `The ${number(count)} people who have this role will move to`,
  successorOfOthers: "Pending invitations and withdrawn accesses with this role will move to",
  changesAtOnce: "What they can do will change at once.",
  othersToo: "Pending invitations and withdrawn accesses follow too.",
  unused: "Nobody has this role.",
};
export default roles;
