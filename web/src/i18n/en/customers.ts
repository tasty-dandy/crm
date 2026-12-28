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
    `${plural(count, "company", "companies")} of ${max}`,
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
  allocated: (size) => `${size} given to customer accounts`,
  inUse: "This server is given to customer accounts: it cannot be removed.",
};
export default customers;
