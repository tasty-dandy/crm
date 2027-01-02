/** What people may do in a company, and how to choose it. */
import type { Texts } from "../index.ts";
import { number, plural } from "../words.ts";

const roles: Texts["roles"] = {
  title: "Roles",
  intro: (tenant) =>
    `What everyone can do in ${tenant}. A role is given to a profile, and a profile to each member.`,
  create: "Create a role",
  example: "Example: Sales",
  allows: "What it allows",
  /** What is done with the records of a type, after its name and at the top of a column. */
  read: "see",
  write: "create and edit",
  archive: "archive",
  merge: "merge",
  /** Where a part of a record cannot be archived on its own. */
  asRecord: "with the record",
  /** Which records a role lets see: after the name of a type, its choices, and in one line. */
  seen: "records seen",
  scopes: { all: "All", team: "Those of the team", own: "Their own" },
  limits: { team: "records of the team", own: "their own records" },
  scopeHelp:
    "“Those of the team”: the records whose owner is in the same team. The team comes from the profile. Without a team, people only see their own records. A record without an owner is only seen by those who see them all.",
  newObjects: "At first, only the administrator sees a new object or a new page, and opens it to the roles they choose.",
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
      ? "The profile that has this role will move to"
      : `The ${number(count)} profiles that have this role will move to`,
  changesAtOnce: "What they can do will change at once.",
  unused: "No profile has this role.",
  used: (names) => `These settings use this role: ${names.join(", ")}. Take it off their buttons first.`,
};
export default roles;
