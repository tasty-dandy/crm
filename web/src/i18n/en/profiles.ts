/** What members get in one go, and how to choose it. */
import type { Texts } from "../index.ts";
import { number } from "../words.ts";

const profiles: Texts["profiles"] = {
  title: "Profiles",
  intro: (tenant) =>
    `What each person working in ${tenant} gets. A profile gives a role, sometimes a team, and is chosen under “Members”.`,
  create: "Create a profile",
  example: "Example: Field sales",
  role: "Role",
  roleHelp: "What it allows. Roles are set under “Roles”.",
  team: "Team",
  teamHelp: "That of the people who have this profile. Teams are set under “Teams”.",
  noTeam: "No team",
  onlyPresets: "This profile is always there: only its presets change.",
  appliesTo: (count) =>
    count === 1
      ? "Your changes will apply at once to the person who has this profile."
      : `Your changes will apply at once to the ${number(count)} people who have this profile.`,
  submit: "Create the profile",
  askDeletion: "Delete the profile…",
  delete: "Delete the profile",
  /** The next profile is chosen just below. */
  successor: (count) =>
    count === 1
      ? "The person who has this profile will move to"
      : `The ${number(count)} people who have this profile will move to`,
  successorOfOthers: "Pending invitations and withdrawn accesses with this profile will move to",
  changesAtOnce: "What they can do will change at once.",
  othersToo: "Pending invitations and withdrawn accesses follow too.",
  unused: "Nobody has this profile.",
};
export default profiles;
