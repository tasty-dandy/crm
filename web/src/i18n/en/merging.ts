import { number, plural } from "../words.ts";

export default {
  merge: "Merge",
  title: (name: string) => `Merge “${name}”`,
  these: (one: string, other: string) => `Merge “${one}” and “${other}”`,
  intro: "The two records become one. Choose the one you keep, then the values that differ.",
  other: "The other record",

  differences: "What differs",
  field: "Field",
  kept: "Record to keep",
  thisOne: "This one",
  keep: (name: string) => `Keep “${name}”`,
  take: (field: string, value: string) => `${field}: ${value}`,
  noDifference: "Both records have the same values.",
  same: (count: number) =>
    count === 1 ? "1 other field is the same. See it" : `${number(count)} other fields are the same. See them`,

  joins: (kept: string) => `What joins “${kept}”`,
  what: "What",
  count: "How many",
  outcome: "Then",
  follows: "Goes to the record you keep.",
  total: (count: number) => `${number(count)} in total.`,
  sameOnBoth: (count: number) => `${number(count)} on both sides, kept once.`,
  stops: (count: number) => plural(count, "stops.", "stop."),

  next: "Continue",
  back: "Back",
  onlyOne: "Only one allowed",
  onlyOneHelp: (what: string) => `“${what}” accepts only one, and each record has its own.`,
  which: "Which one do you keep?",
  ofRecord: (name: string) => `On “${name}”`,

  sure: (other: string, kept: string) => `Merge “${other}” into “${kept}”?`,
  final: "A merge cannot be undone.",
  finalHelp: (other: string, kept: string) => `“${other}” will be archived, and will lead to “${kept}”.`,
  some: (what: string, count: number) => `${what} (${number(count)})`,
  leaving: (what: string[]) => `Move to the other record: ${what.join(", ")}.`,
  stopping: (what: string[]) => `Stop: ${what.join(", ")}.`,
  failed: "The merge could not be completed. Nothing changed.",
  changed: "One of the two records changed while you were choosing. Please check again.",

  merged: "Merged",
  into: "Merged into",
  when: (day: string, by: string | null) => `on ${day}${by ? `, by ${by}` : ""}`,
  onlyRead: "Read only. It cannot be restored. Looking for its old number leads to the record that was kept.",
  told: "merged this record with another one",
  stoppedBy: "The two merged records both followed this workflow.",
};
