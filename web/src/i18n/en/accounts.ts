import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const accounts: Texts["accounts"] = {
  statuses: { prospect: "Prospect", customer: "Customer", inactive: "Inactive" },
  kind: {
    edit: "Edit the account",
    toEdit: "To edit accounts",
    archived: "Account archived.",
    nowArchived: "The account is now archived.",
    nowRestored: "The account has been restored.",
    unknown: "Account not found",
    unknownHelp: "Check the address, or look for the account in the list.",
  },
  /** Its page, for those who compose it. */
  page: {
    from: "An account",
    seenBy: "The roles that may see accounts.",
    createFirst: "Create an account to see the page with real data.",
  },
  list: {
    search: "Search for a name",
    create: "New account",
    archived: "Archived accounts",
    noneArchived: "No archived account",
    seeArchived: "See archived accounts",
    seeAll: "Back to accounts",
    welcome: "Your first customer is waiting for you",
    welcomeHelp: "Add an account to get started. A few details are enough.",
    noMatch: "No matching account",
    noMatchHelp: "Try another name, or fewer filters.",
    count: (count) => plural(count, "account", "accounts"),
  },
  account: "Account",
  allStatuses: "All statuses",
  allIndustries: "All industries",
  noIndustry: "No industry",
  lastChange: "Last change",

  create: "Create the account",
  toCreate: "To create an account",
  askedForEach: (tenant) => `${tenant} asks for it for every account.`,
  restLater: "The rest is filled in later, from the record.",

  progress: "Progress",
  makeCustomer: "Mark as customer",
  makeCustomerAgain: "Mark as customer again",
  bravo: "Well done!",
  nowCustomer: (name) => `${name} is now your customer.`,
  customerAgain: (name) => `${name} is your customer again.`,
  seeParent: "See the parent account",
  hiddenParent: "An account that you cannot see",

  addAddress: "Add an address",
  editAddress: "Edit the address",
  removeThisAddress: (line) => `Remove the address ${line}`,
  noAddress: "No address",
  usedFor: "Used for",
  addressLine: "Address",
  addressMore: "Address line 2",
  postalCode: "Postcode",
  city: "City",
  country: "Country",
  countryAtFirst: (tenant) => `The country of ${tenant} to start with.`,
  withoutCountry: "Without a country, nothing is checked.",
  /** Beside an address. */
  isPrimary: "Main",
  primaryHelp: "Its city is shown at the top of the record.",
  replacesPrimary: (which: string) => `It will take the place of “${which}”.`,
  /** After an address, in the history. */
  notPrimary: (which: string) => `${which} is no longer the main address`,
  saveAddress: "Save the address",
  removingAddress: "Remove this address?",
  removeAddress: "Remove the address",
  addressAdded: "added an address",
  addressUpdated: "edited an address",
  addressRemoved: "removed an address",
  statusChanged: "changed the status",

  industries: {
    noneYet: "No industry yet. An administrator creates them in “Modules”.",
    deleted: "Deleted industry",
  },
};
export default accounts;
