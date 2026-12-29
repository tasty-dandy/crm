import type { Texts } from "../index.ts";

const common: Texts["common"] = {
  colon: ": ",
  optional: "(optional)",
  name: "Name",
  type: "Type",
  required: "Required",
  yes: "Yes",
  no: "No",
  notFilled: "Not filled in",
  administrator: "Administrator",
  member: "Member",

  save: "Save",
  cancel: "Cancel",
  close: "Close",
  edit: "Edit",
  change: "Change",
  delete: "Delete",
  remove: "Remove",
  add: "Add",
  archive: "Archive",
  restore: "Restore",
  retry: "Try again",

  editThis: (name) => `Edit ${name}`,
  deleteThis: (name) => `Delete ${name}`,
  removeThis: (name) => `Remove ${name}`,
  archiveThis: (name) => `Archive ${name}`,
  restoreThis: (name) => `Restore ${name}`,
  moveUp: (name) => `Move ${name} up`,
  moveDown: (name) => `Move ${name} down`,
  editing: (name) => `Edit “${name}”`,
  deleting: (name) => `Delete “${name}”?`,
  noWayBack: "This cannot be undone.",

  inLanguage: (label, language) => `${label} (${language})`,
  untranslated: (language) => `Without a translation, the ${language} name is shown.`,

  loading: "Loading…",
  notShown: "This page cannot be shown",
  unexpected: "Something unexpected went wrong.",
  show: "Show",
  hide: "Hide",
  showTyping: "Show what is typed",
  hideTyping: "Hide what is typed",

  leaving: "Leave without saving?",
  leavingLoses: "Your changes will be lost.",
  keepTyping: "Keep editing",
  leave: "Leave without saving",

  readOnly: "Read only.",
  askAccess: (purpose, tenant) => `${purpose}, ask an administrator of ${tenant} for access.`,

  justNow: "Just now",
  today: "Today",
  yesterday: "Yesterday",
};
export default common;
