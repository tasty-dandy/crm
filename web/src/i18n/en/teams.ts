/** The teams of a company, and who is in them. */
import type { Texts } from "../index.ts";
import { number } from "../words.ts";

const teams: Texts["teams"] = {
  title: "Teams",
  intro: (tenant) =>
    `The teams of ${tenant}. Everyone is in that of their profile. The team does not change what they can do.`,
  create: "Create a team",
  example: "Example: Northern team",
  nameHelp: "People join it through their profile, under “Profiles”.",
  noProfile: "No profile has this team",
  submit: "Create the team",
  askDeletion: "Delete the team…",
  delete: "Delete the team",
  leaves: (count) =>
    count === 1
      ? "The profile that has this team will have none. Rights do not change."
      : `The ${number(count)} profiles that have this team will have none. Rights do not change.`,
  unused: "No profile has this team.",
  chosenOn: (records) => `This team is chosen on ${records}.`,
  replacement: "Team that replaces it",
  noReplacement: "None",
};
export default teams;
