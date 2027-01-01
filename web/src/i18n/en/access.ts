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
  connections: "My connections",
  newKey: "New API key",
  noConnection: "No connection",
  noConnectionHelp: "An API key lets an application work for you, with one of your access profiles. An agent, such as Claude, connects without a key.",
  /** Before the link to the contract of the API. */
  forDevelopers: "An application written by you or by a contractor?",
  documentation: "API documentation",
  kinds: { key: "API key", agent: "Agent" },
  kind: "Type",
  profile: "Access profile",
  end: "End",
  endless: "No end",
  lastCall: "Last call",
  never: "never",
  state: "State",
  states: { active: "Active", suspended: "Suspended", ended: "Ended", cut: "Cut off" },
  suspended: "Your role no longer lets you create an API key. Your keys are suspended, and will work again if this permission is given back to you.",
  usedBy: (names) =>
    `Used by: ${names}.`,
  notUsed: "Used by: no connection.",
  inUse: (count, names) =>
    count === 1
      ? `One connection uses this profile: ${names}. The change applies to its next call.`
      : `${count} connections use this profile: ${names}. The change applies to their next call.`,
  successor: (count) =>
    count === 1 ? "One connection uses it. Which profile replaces it?" : `${count} connections use it. Which profile replaces it?`,
  profileFirst: "Start with an access profile",
  profileFirstHelp: "It says what the key can do. You will then come back to the key.",
  keyExample: "Example: Website",
  keyName: "The name of the application that uses it. It appears in the history of the records.",
  ends: { days: "In 90 days", year: "In 1 year", date: "On a date", never: "No end" },
  lastDay: "Last day",
  until: (day) =>
    `It will work until ${day} included.`,
  endlessHelp: "It will work until you cut it off.",
  createKey: "Create the key",
  ready: "Your key is ready",
  copyNow: "Copy it now: it will never be shown again.",
  key: "API key",
  copiedKey: "I have copied the key",
  leavingKey: "This key will never be shown again. If you have not copied it, you will have to create another one.",
  stay: "Stay",
  askCut: "Cut off…",
  cutOne: (name) =>
    `Cut off “${name}”`,
  cutTitle: (name) =>
    `Cut off “${name}”?`,
  cutHelp: "Its calls will be refused at once. A connection that is cut off cannot be restored: you will have to create a new key.",
  cut: "Cut off the connection",
};

export default access;
