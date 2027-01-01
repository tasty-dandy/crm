/** The programs that work for the members of a company, for whoever manages them. */
import type { Texts } from "../index.ts";

const connections: Texts["connections"] = {
  title: "API connections",
  search: "Search for a name or a person",
  anyKind: "All types",
  filters: { active: "Active", suspended: "Suspended", ended: "Ended", cut: "Cut off", all: "All states" },
  owner: "Owner",
  count: (count) =>
    count === 1 ? "1 connection" : `${count} connections`,
  none: "No connection",
  noneHelp: (agent, key) =>
    `The agents and the API keys of your members will appear here. To let someone create some, check ${agent} or ${key} in their role.`,
  openRoles: "Open the roles",
  noMatch: "No connection matches",
  noMatchHelp: "Search for something else, or also look at those that no longer work.",
  seeAll: "See all connections",
  all: "All connections",
  gone: "This connection does not exist",
  made: {
    key: (owner, day) =>
      `API key of ${owner}, created on ${day}.`,
    agent: (owner, day) =>
      `Agent of ${owner}, authorised on ${day}.`,
  },
  may: "What it can do",
  wouldDo: "What it will be able to do",
  over: "Nothing any more: it no longer works.",
  suspended: (owner) =>
    `The role of ${owner} no longer allows this type of connection. It is suspended, and will work again if this permission is given back.`,
  limited: (owner) =>
    `This is its access profile, limited by the current permissions of ${owner}. Only its owner changes this profile, in their own space.`,
  cutHelp: (owner) =>
    `This connection belongs to ${owner}. Its calls will be refused at once, and it cannot be restored.`,
  cutOn: (day, name) =>
    name ? `Cut off on ${day} by ${name}.` : `Cut off on ${day}.`,
  cutBy: (name) =>
    `by ${name}`,
  toOpen: "To manage API connections",
};

export default connections;
