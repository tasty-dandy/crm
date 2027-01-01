/** The rules of the company that refuse an action, and going on in spite of them. */
import { enumeration } from "../words.ts";

export default {
  /** Group of the rules in the grid of an object. */
  title: "“Refuse an action” rules",
  kind: "Refuse an action",
  add: "Add a rule",
  create: "Add the rule",
  created: (name: string) => `The rule “${name}” is added.`,
  delete: "Delete the rule",
  deleted: (name: string) => `The rule “${name}” is deleted.`,
  deleting: "The action will be allowed again. No record changes.",
  none: "No rules.",
  /** What a rule does, on its line. */
  when: (action: string, guard: string) => `${action}, refused if “${guard}”`,
  toFix: "Needs fixing",
  /** A field or a role that a rule still has. */
  gone: "Deleted since",
  /** The fields that make the rule refuse, and that it also keeps from being changed. */
  stuck: (fields: string[]) =>
    `If ${enumeration(fields.map((one) => `“${one}”`))} triggers the rule, nobody will be able to correct it any more: the rule will refuse that change too.`,
  broken: (name: string) => `The rule “${name}” can no longer be checked: it needs fixing. Until then, it refuses.`,

  /** Going on all the same. */
  override: "Override…",
  anyway: { create: "Create anyway", edit: "Edit anyway", archive: "Archive anyway", restore: "Restore anyway", other: "Continue anyway" },
  question: (what: string) => `${what}?`,
  rules: (names: string[]) =>
    `${names.length === 1 ? "Rule: " : "Rules: "}${enumeration(names)}`,
  why: "Reason",
  whyHelp: "Kept in the history of the record.",
  once: "Only for this action.",
  /** In the history, after the name of who did it. */
  overrode: (rule: string) => `overrode the rule “${rule}”`,
};
