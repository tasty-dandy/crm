/** The rules that refuse the same record twice, and the archived records like a new one. */
import { number, plural } from "../words.ts";

export default {
  /** Group of the rules in the grid of an object. */
  title: "Duplicates",
  kind: (table: string) => `Duplicate rule of “${table}”`,
  add: "New duplicate rule",
  create: "Create the rule",
  created: (name: string) => `The rule “${name}” is created.`,
  delete: "Delete the rule",
  deleted: (name: string) => `The rule “${name}” is deleted.`,
  deleting: "Duplicates will be possible again. No record changes.",
  together: "Fields compared together",
  togetherHelp: "An empty field is never compared.",
  /** Name of each line, from 1. */
  field: (index: number) => `Field ${index}`,
  addField: "Add a field",
  removeField: "Remove this field",
  comparison: "Comparison",
  ifDuplicate: "If it is a duplicate",
  refused: "The record is refused",
  /** Of a rule about the rows of a linked table. */
  shared: "Two records will no longer be able to share the same value.",
  sharedEmail: "Two contacts will no longer be able to share an e-mail, like contact@company.com.",
  /** What the rule finds among the records there are. */
  today: "Today",
  found: "Duplicates",
  chooseFirst: "Choose the fields first.",
  none: (records: number) => `No duplicate among ${plural(records, "record", "records")}.`,
  some: (count: number) => `${plural(count, "record is", "records are")} duplicated.`,
  correct: "Correct them first. The same check is made before going to production.",
  /** Above what goes to the production. */
  correctThere: "Correct them in production first.",
  /** After the names of the others. */
  hidden: (count: number) => `${plural(count, "record", "records")} that you do not see`,
  more: "Only the first ones are shown.",
  open: "Open this record",
  /** A new record is the same as one that was archived. */
  archived: "An archived record already exists",
  /** After its name. */
  archivedOn: (day: string, by: string | null) => `archived on ${day}${by ? ` by ${by}` : ""}`,
  same: (fields: string) => `Same value: ${fields}`,
  which: "Which one?",
  anyway: "Create anyway",
  copy: "Copy its information",
  restore: "Restore it",
  anywayHelp: "A new record, with no link to the old one.",
  copyHelp: "What you typed is completed with what it has. You check, then save a new record.",
  restoreHelp: "The old record comes back, with its history. What you typed is given up.",
  abandon: "Restore the old record?",
  abandonHelp: "What you typed here will be lost.",
  copied: (name: string) => `Completed with “${name}”. Check, then save: a new record will be created.`,
  along: (what: string) => `Will be copied too: ${what}.`,
  leftOut: (what: string) => `Not copied, as this choice no longer exists: ${what}.`,
  notRestored: "This record cannot be restored.",
  /** In a history, before the name of the record. */
  twin: "Identical archived record",
  /** A field of a rule can also be only alike: then the rule tells people, and refuses nothing. */
  alike: {
    warned: "We warn",
    warnedHelp: "A likeness can be wrong: it never refuses anything.",
    /** What the rule finds among the records there are. */
    found: "Likenesses",
    some: (count: number, more: boolean, records: number) => `${plural(count, "likeness", "likenesses")}${more ? " or more" : ""} among ${plural(records, "record", "records")}.`,
    none: (records: number) => `No likeness among ${plural(records, "record", "records")}.`,
    among: (count: number) => `Only the last ${number(count)} records are looked at here. The rule itself applies to all of them.`,
    record: "Record",
    looksLike: "Looks like",
    /** Before a record that looks like others is saved. */
    title: (several: boolean): string => (several ? "Some records look like yours" : "A record looks like yours"),
    help: "Is it the same one? Nothing is saved yet.",
    archived: "archived",
    open: "Open",
    openBeside: (name: string) => `Open “${name}” in a new tab`,
    back: "Go back to what I typed",
    save: "Save anyway",
    /** In a history, before the name of the record. */
    made: "Record that looks like it",
  },
};
