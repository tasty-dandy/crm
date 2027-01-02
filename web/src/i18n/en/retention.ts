import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const retention: Texts["retention"] = {
  title: "How long records are kept",
  intro: "Then the “GDPR” fields are emptied and the record is archived. This is announced 30 days before.",
  type: "Type of record",
  kept: "Kept for",
  since: "Counted from",
  soon: "Soon concerned",
  actions: "Setting",
  years: (years) => plural(years, "year", "years"),
  noLimit: "No limit",
  lastActivity: "Last activity",
  none: "None",
  records: (count) => plural(count, "record", "records"),
  personal: (count) => plural(count, "“GDPR” field", "“GDPR” fields"),
  archived: "Archived",
  set: "Set in Modules",
  setFor: (name) => `Set in Modules: ${name}`,
  see: (name, count) =>
    `${name}: ${plural(count, "record soon concerned", "records soon concerned")}`,
  told: (count, empties) =>
    `${plural(count, "record", "records")} soon ${empties ? "anonymised" : "archived"}. If nothing is done, this happens on the date shown.`,
  nobody: "No record. A record appears here 30 days before.",
  activityOn: (day) => `Last activity on ${day}.`,
  dateOn: (name, day) => `${name}: ${day}.`,
  dueOn: (day, empties) => (empties ? `Anonymised on ${day}.` : `Archived on ${day}.`),
  endless: (count) =>
    `This object has ${plural(count, "“GDPR” field", "“GDPR” fields")} and no duration. The law asks for a limited one.`,
  more: (count) => plural(count, "more record", "more records"),
  from: (_, day, empties) => `will be ${empties ? "anonymised" : "archived"} from ${day}.`,
  undated: (count, date) =>
    count > 1
      ? `${plural(count, "", "records")} have no “${date}”: they are kept as long as it is empty.`
      : `1 record has no “${date}”: it is kept as long as it is empty.`,
  sooner: "Records kept for a shorter time",
  by: (when, person) => (person ? `Anonymised on ${when} by ${person}.` : `Anonymised on ${when}.`),
  closed: "This record can no longer be changed.",
};
export default retention;
