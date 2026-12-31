/** Customer accounts, and what they may use. */
import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const customers: Texts["customers"] = {
  title: "Customer accounts",
  intro: "Give each customer account what it needs to create its companies.",
  none: "No customer account yet. Everyone who signs up creates theirs.",
  createdBy: (name, email, when) => `Created by ${name} (${email}). ${when}.`,
  without: "No resources",
  allocate: "Give resources",
  allocateThis: "Give resources",
  tenants: "Number of companies",
  tenantsOf: (count, max) =>
    `${plural(count, "company", "companies")}${max === null ? ", no limit" : ` of ${max}`}`,
  unlimited: "No limit",
  spaceOf: (used, space) => `${used} of ${space}`,
  unknownUse: "Used space unknown",
  space: "Space for all of them, in GB",
  server: "Server of the next companies",
  left: (size) => `${size} left to give`,
  noSpace: "Space to be set",
  over: (left) => `This server only has ${left} left to give. You can go on, but it could fill up.`,
  fewer: (count) =>
    `This customer account already has ${plural(count, "company", "companies")}. None will be deleted, but it will not be able to create more.`,
  less: (used) => `Its companies already take ${used}. Nothing will be deleted.`,
  moved: "Its current companies stay on their server. Only the next ones will go to this one.",
  copies: {
    title: "Copies",
    help: "A copy is for trying settings without touching production.",
    allowed: "Allow copies",
    count: "Number of copies",
    space: "Space for all copies, in GB",
    servers: "Servers where copies can go",
    of: (count: number, max: number | null) =>
      `${plural(count, "copy", "copies")}${max === null ? ", no limit" : ` of ${max}`}`,
    over: (server: string, left: string) =>
      `${server} only has ${left} left to allocate to copies. You can continue, but it could fill up.`,
    fewer: (count: number) =>
      `This customer account already has ${plural(count, "copy", "copies")}. None will be deleted, but no more can be created.`,
    less: (used: string) => `Its copies already take up ${used}. Nothing will be deleted.`,
    levels: { soon_full: "Copies almost full", full: "Copies full", blocked: "Entry blocked in copies" },
  },
  allocated: (size) => `${size} given to customer accounts`,
  inUse: "This server is given to customer accounts: it cannot be removed.",
  levels: { soon_full: "Almost full", full: "Out of space", blocked: "Entries blocked" },
  addSpace: "Add space",
  addSpaceTo: (name) => `Add space to ${name}`,
  warnings: {
    soon_full: "The space is almost full.",
    full: "The space is full.",
    blocked: "Entries are blocked.",
    soonHelp: "Ask for more space before you reach the limit.",
    fullHelp: (limit) =>
      `At ${limit}, nobody will be able to save anything. You can no longer create companies.`,
    blockedHelp:
      "Your teams can view and delete, but no longer save anything, until an administrator of the CRM adds space.",
    blockedForMembers:
      "Your company has run out of space. You can view and delete, but no longer add or change anything. Tell the administrator of your company.",
  },
  mine: {
    tenants: "Companies",
    countOf: (count, max) =>
      max === null ? `${count}, no limit` : `${count} of ${max}`,
    space: "Space",
    free: (size) => `${size} available`,
    first: "Create your first company",
    full: (max) =>
      `Your customer account has reached its limit: ${plural(max, "company", "companies")}. To create another one, ask the administrator of the CRM.`,
    yoursToGive: "It is up to you to give it a server and some space, since you administer this CRM.",
    administrator: "You administer this CRM.",
    own: "Your own companies",
    ownHelp: "Creating companies takes a customer account. You can have one too.",
    noAccess: "You have no access to it",
    notOpen: "Its creation is not finished",
    letIn: "Give me access",
    letInLabel: (tenant) => `Give me access to ${tenant}`,
    elsewhere: "In other customer accounts",
  },
  change: (name) => `${name}, change customer account`,
  admins: {
    title: "Administrators",
    intro: (customer) => `They create the companies of ${customer} and keep an eye on their space.`,
    alone: "Nobody else administers this customer account. Invite a second person, so that someone can still manage it if you are away or leave.",
    removeLabel: (name) => `Remove ${name}`,
    removeTitle: (name) => `Remove ${name}?`,
    removeHelp: (name, customer) =>
      `${name} will no longer be able to create companies for ${customer}, or to invite administrators.`,
    accessKept: "Their access to the companies does not change.",
    join: (customer) => `Administer ${customer}`,
    invitedBy: (name) =>
      `${name} invites you to administer this customer account: create its companies and keep an eye on their space.`,
    accept: "Accept the invitation",
  },
};
export default customers;
