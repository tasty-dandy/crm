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
  /** Its page, for those who compose it. */
  page: {
    from: "A contact",
    seenBy: "The roles that may see contacts.",
    createFirst: "Create a contact to see the page with real data.",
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
  changeLink: "Edit the link",
  editLink: (name) => `Edit the link: ${name}`,
  removingLink: "Remove this link?",
  removingLinkHelp: (contact, account) =>
    `${contact} will no longer be a contact of ${account}. Both records are kept.`,
  removeLink: "Remove the link",

  accountAdded: "added an account",
  accountRemoved: "removed an account",
  jobTitleChanged: "changed the job title",
  linkChanged: "changed the link to an account",

  /** Nobody can tell who it was any more. */
  anonymising: {
    title: (name) => `Anonymise ${name}?`,
    gone: "Their name, emails, phones and other personal data disappear from their record, from the history and from the messages received.",
    shared: (count) =>
      count === 1
        ? "1 message received is also about someone else."
        : `${count} messages received are also about other people.`,
    /** About the data of the others there. */
    sharedHelp: () => "Their data will be emptied there too.",
    see: "See it",
    final: "This is permanent.",
    finalHelp: "Nobody will be able to undo it.",
    inactive: "Deactivated",
    by: (when, person) => (person ? `Anonymised on ${when} by ${person}.` : `Anonymised on ${when}.`),
    closed: "This record can no longer be changed.",
    told: "anonymised the person",
  },
  retention: {
    title: "Personal data",
    copy: "In a test environment, contacts are already masked. The duration is set in production.",
    without: "People without activity",
    after: "Anonymise a contact after",
    years: (years) =>
      years === 1 ? "1 year without activity" : `${years} years without activity`,
    help: "From 1 to 10 years. Accounts are not affected.",
    activity: "What counts as an activity:",
    activities: [
      "their record is created or changed;",
      "a meeting, an opportunity or something else is linked to their record;",
      "a message received from another program speaks of them.",
    ],
    reading: "Opening the record does not count.",
    shorter: (years, count) => {
      const after = years === 1 ? "1 year" : `${years} years`;
      return count === 1
        ? `With ${after}, 1 contact will be anonymised in 30 days.`
        : `With ${after}, ${count} contacts will be anonymised in 30 days.`;
    },
    shorterHelp: () => "This is final. You can still keep them until then.",
    see: (count) => (count === 1 ? "See the contact" : `See the ${count} contacts`),
    change: (years) => (years === 1 ? "Change to 1 year" : `Change to ${years} years`),
    added: (years) =>
      years === 1 ? "Anonymised with 1 year" : `Anonymised with ${years} years`,
    soon: "Soon anonymised",
    nobody: "Nobody. A contact appears here 30 days before.",
    told: (count) =>
      count === 1
        ? "1 contact. If nothing is done, this happens on the date shown."
        : `${count} contacts. If nothing is done, this happens on the dates shown.`,
    noAccount: "No account.",
    dates: (last, due) => `Last activity on ${last}. Anonymised on ${due}.`,
    kept: "kept the contact for longer",
  },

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
};
export default contacts;
