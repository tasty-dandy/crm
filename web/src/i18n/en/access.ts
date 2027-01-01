/** What a person lets applications and agents do for them. */
import type { Texts } from "../index.ts";

const access: Texts["access"] = {
  title: "API access",
  intro: (tenant) =>
    `What you let an application or an agent do for you in ${tenant}. An access profile never goes beyond your own permissions.`,
  mine: "My access profiles",
  create: "New access profile",
  empty: "No access profile",
  emptyHelp: "An access profile says what an application or an agent can do for you. It never goes beyond your own permissions. Create one or several, and use them again.",
  example: "Example: Read only",
  choose: "You only see your own permissions. Uncheck those that the application must not have.",
  missing: "“–”: you do not have this permission, so you cannot give it.",
  notYours: "you do not have this permission",
  noRight: "Your role does not give you any permission to put in an access profile yet.",
  lost: (count, rights) =>
    count === 1
      ? `You no longer have this permission: ${rights}. It has no effect, and will work again if it is given back to you.`
      : `You no longer have these permissions: ${rights}. They have no effect, and will work again if they are given back to you.`,
  gained: (count, rights) =>
    count === 1
      ? `You have been given a new permission since: ${rights}. It is not checked.`
      : `You have been given new permissions since: ${rights}. They are not checked.`,
  submit: "Create the access profile",
  askDeletion: "Delete the access profile…",
  delete: "Delete the access profile",
  unused: "No connection uses it.",
  toOpen: "To create access profiles",
};

export default access;
