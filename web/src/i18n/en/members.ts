/** Those who work in a company, and the invitations. */
import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const members: Texts["members"] = {
  title: "Members",
  intro: (tenant) => `The people who work in ${tenant}, and what they can do there.`,
  profile: "Profile",
  withRole: (role) => `Gives the role “${role}”.`,
  memberHelp: "Works on accounts and contacts. Cannot change the settings.",
  administratorHelp: "Does everything, including settings and members.",
  removed: "Access withdrawn",
  restore: "Give access back",
  restoreLabel: (name) => `Give access back to ${name}`,
  askRemoval: "Withdraw access…",
  remove: "Withdraw access",
  removeTitle: (name) => `Withdraw access from ${name}?`,
  removeHelp: (name, tenant) =>
    `${name} will no longer be able to enter ${tenant}. Their name stays in the history, and you can give them access back.`,
  /** What someone who leaves has, and who takes it over. */
  handover: {
    role: "The person is",
    owner: "Owner",
    field: (field) => `In “${field}”`,
    on: "On",
    takesOver: "Who takes over",
    records: (count) => plural(count, "record", "records"),
    nobody: "Nobody",
  },
  nobody: "No owner",

  /** Those of the customer accounts too. */
  you: "You",
  invite: "Invite someone",
  emailHelp: "You will send them the invitation link yourself.",
  createLink: "Create the link",
  waiting: (until) => `Invitation pending, valid until ${until}`,
  cancel: "Cancel the invitation",
  cancelLabel: (email) => `Cancel the invitation of ${email}`,
  sendLink: (email) => `Send this link to ${email}`,
  link: "Invitation link",
  linkHelp: "It works once, for 7 days. It will not be shown again after this page: if you lose it, cancel the invitation and start over.",
  copy: "Copy the link",
  copied: "Link copied.",

  /** When the CRM sends it. */
  sent: (until) => `Invitation sent, valid until ${until}`,
  sending: "Sending…",
  notSent: "The email was not sent.",
  retrying: "The CRM tries again by itself for an hour.",
  resend: "Send again",
  resendLabel: (email) => `Send the invitation to ${email} again`,
  byHand: "Hand over a link myself",
  byHandLabel: (email) => `Hand over a link to ${email} myself`,
  renewHelp: "Sending again makes a new link. The former one no longer works.",
  sentHelp: "The CRM sends them the invitation link, valid for 7 days.",
  send: "Send the invitation",
  emailLanguage: "Language of the email",

  /** Until when someone receives no new record. */
  absence: {
    myProfile: "My profile",
    title: "New records",
    day: "Until",
    mine: "My records stay mine. I receive no new one up to and including this day.",
    theirs: "Their records stay theirs. They are given no new one up to and including this day.",
    receives: "Receives new records",
    receivers: "Who receives new records",
    managers: "Whoever manages the members can change it for someone else. Each person can also change it in “My profile”.",
    until: (day) => `Away until ${day}`,
    named: (name, absence) => `${name} (${absence.toLowerCase()})`,
  },
};
export default members;
