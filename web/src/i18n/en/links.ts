/** The fields that lead to a record of another object. */
import type fr from "../fr/links.ts";

const links: typeof fr = {
  /** In the settings. */
  to: "To",
  pick: "Choose in the diagram",
  picking: "In the diagram, click the object that this field leads to.",
  missing: "Is an object missing? Its module is not ticked in “Needs”.",
  /** The guards of a link. */
  constraint: "Constraint",
  constraintHelp: "The record chosen has to meet this guard. Otherwise, nothing is saved.",
  noConstraint: "None",
  searchFilter: "Search filter",
  searchFilterHelp: "The search only offers the records that meet this guard. Nothing is refused.",
  noSearchFilter: "None",
  chooseModules: "Choose the modules needed",
  saveAndReturn: "Save and go back to the field",
  modulesSaved: "The modules needed are saved. Carry on with your field.",
  /** Of an object seen from that of another module. */
  elsewhere: "This object comes from another module: it is changed on its own page.",
  elsewhereShort: "Object of another module",
  ofAnother: "from another module",

  /** In the records. */
  search: (name) => `Search in “${name}”`,
  noMatch: "No record matches.",
  /** Until its name is known. */
  reading: "…",
  hidden: "Record that you cannot see",
  archived: (name) => `${name} (archived)`,
  archivedNote: "Archived",

  /** What comes with a module only leads to what comes with one. */
  delivered: "Only the data delivered with the module can be chosen.",
  noneDelivered: "No delivered data matches.",
};
export default links;
