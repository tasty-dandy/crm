/** What relates two records of any objects, and its types. */
import { plural } from "../words.ts";

export default {
  title: "Relations",
  type: "Type of relation",
  types: "Types of relation",
  typesOf: (module: string) => `Types of relation of the module “${module}”`,
  newType: "New type of relation",
  seeAll: "See all the types",
  none: "No type of relation.",
  intro: "A relation links two records, of the same object or not: “Brought by”, “Partner of”. It can be added in the production too.",
  /** In the production, where the other settings cannot be changed. */
  inProduction: "Objects, pages and automations are changed in a copy. The types of relation are changed here.",
  between: "Between",
  /** In the table of the types. */
  oneWay: "One way",
  otherWay: "The other way",
  usage: "Used",
  never: "never",
  used: (count: number) => plural(count, "time", "times"),
  usedHelp: (times: string) => `Used ${times}: it can be archived, and its objects no longer change.`,
  /** Its relations were all removed. */
  usedBefore: "no longer",
  usedBeforeHelp: "Was used before: it can be archived, and its objects no longer change.",
  neverUsed: "Never used: all of it can still change, and it can be deleted.",
  archivedType: "Archived: its relations can still be seen, and nobody adds any.",
  archived: "Archived",
  deleteType: "Delete the type",
  one: "Only one",
  many: "Several",
  noCondition: "No condition",
  /** What « one » or « several » means for these objects. */
  can: (from: string, to: string, several: boolean) =>
    several
      ? `A “${from}” record can be related to several “${to}” records.`
      : `A “${from}” record is related to only one “${to}” record.`,
  /** On the page of a record. */
  relation: "Relation",
  record: "Record",
  middle: "In the middle",
  relate: "Relate to a record",
  empty: "No relation.",
  /** One of the two records no longer meets what the type asks. */
  offGuard: "Off conditions",
  offGuardHelp: "“Off conditions”: one of the two records no longer meets the condition of the relation. The relation stays.",
  which: "Which relation",
  noneOffered: "No relation is possible for this record.",
  whichRecord: "Which record",
  search: "Search by name",
  noMatch: "No record matches.",
  onlyThose: (guard: string) => `Only the records that meet “${guard}” are offered.`,
  submit: "Relate",
  removing: "Remove the relation?",
  /** Ended by a full stop, then by what its history keeps. */
  noLonger: (relation: string, record: string) => `${relation}: ${record}. Both records stay`,
  middleArchived: (object: string) => `The “${object}” record that goes with it will be archived.`,

  /** In the history, after the name of who did it. */
  did: {
    added: (name: string | null) => (name ? `added a relation “${name}”` : "added a relation"),
    changed: (name: string | null) => (name ? `changed the relation “${name}”` : "changed a relation"),
    removed: (name: string | null) => (name ? `removed the relation “${name}”` : "removed a relation"),
  },
  /** Where a version is put in production. */
  replaces: "This type of relation is already in the production: it is replaced, and its relations stay.",
};
