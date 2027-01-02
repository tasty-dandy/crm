/** A field that the CRM fills in with a number: its counter, and the rule that writes it. */
import type fr from "../fr/numbers.ts";
import { plural } from "../words.ts";

export default {
  next: "Next number, here",
  advance: "Move on",
  advanceTitle: "Move the counter on",
  example: (name) => `Example with “${name}”`,
  exampleAlone: "Example",
  free: "Trying takes no number.",
  nothing: "Nothing: the rule gives no number.",
  same: "This rule does not count: two records will have the same number, and the second one will be refused.",
  all: "All the counters",
  none: "No counter",
  detail: (next) => `next: ${next}`,
  given: "Given when it is saved. Read only.",
  later: "Given when it is saved",
  mark: (name) => `Number “${name}”?`,
  marked: (count) => `${plural(count, "record already exists. It will get a number", "records already exist. They will get a number, in the order they were made")}.`,
  go: "Continue",
} satisfies typeof fr;
