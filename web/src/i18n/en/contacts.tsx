import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const contacts: Texts["contacts"] = {
  kind: {
    edit: "Edit the contact",
    toEdit: "To edit contacts",
    archived: "Contact archived.",
    nowArchived: "The contact is now archived.",
    nowRestored: "The contact has been restored.",
    unknown: "Contact not found",
    unknownHelp: "Check the address, or look for the contact in the list.",
  },
  list: {
    search: "Search for a name, an email, a number",
    create: "New contact",
    archived: "Archived contacts",
    noneArchived: "No archived contact",
    seeArchived: "See archived contacts",
    seeAll: "Back to contacts",
    welcome: "Your first contact is waiting for you",
    welcomeHelp: "Add a person to get started. Their name is enough.",
    noMatch: "No matching contact",
    noMatchHelp: "Try another name, or fewer filters.",
    count: (count) => plural(count, "contact", "contacts"),
  },
  contact: "Contact",
  noContact: "No contact",
  noAccount: "No account",
  noJobTitle: "No job title",
  ofAccount: (account) => <>Contacts of {account}</>,
  seeAll: "See all contacts",
  seeThese: (count) => `See the ${count} contacts`,

  create: "Create the contact",
  toCreate: "To create a contact",
  roleAt: (account) => `Their role at ${account}.`,
  askedForEach: (tenant) => `${tenant} asks for it for every contact.`,

  addContact: "Add a contact",
  addAccount: "Add an account",
  account: "Account",
  notKnownYet: "Is this person not in your contacts yet?",
  createOne: "Create a contact",
  searchContact: "Search for a contact",
  searchAccount: "Search for an account",
  noAccountFound: "No matching account.",
  noContactFound: "No matching contact.",
  chooseInList: "Choose from the list.",
  someoneAt: (contact, account) => `${contact} at ${account}`,
  editJobTitle: (name) => `Edit the job title: ${name}`,
  saveJobTitle: "Save the job title",
  removingLink: "Remove this link?",
  removingLinkHelp: (contact, account) =>
    `${contact} will no longer be a contact of ${account}. Both records are kept.`,
  removeLink: "Remove the link",

  accountAdded: "added an account",
  accountRemoved: "removed an account",
  jobTitleChanged: "changed the job title",

  reach: "Contact details",
  noReach: "No email or phone",
  emails: {
    label: "Email",
    add: "Add an email",
    edit: "Edit the email",
    removing: "Remove this email?",
    added: "added an email",
    updated: "edited an email",
    removed: "removed an email",
  },
  phones: {
    label: "Phone",
    add: "Add a phone",
    edit: "Edit the phone",
    removing: "Remove this phone?",
    added: "added a phone",
    updated: "edited a phone",
    removed: "removed a phone",
  },
  emailTypes: {
    title: "Email types",
    help: "The choices offered for the email of a contact, in this order.",
    example: "Example: Billing",
  },
  phoneTypes: {
    title: "Phone types",
    help: "The choices offered for the phone of a contact, in this order.",
    example: "Example: Switchboard",
  },
  /** Fields that a contact had before its lists. */
};
export default contacts;
