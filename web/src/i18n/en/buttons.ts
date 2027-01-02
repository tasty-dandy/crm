import type { Texts } from "../index.ts";

const texts: Texts["buttons"] = {
  confirmation: "Confirmation",
  /** With the roles too, at a step of a workflow. */
  rules: "Confirmation and rights",
  confirm: "Ask “Are you sure?”",
  confirmHelp: "Nothing happens until the person confirms.",
  confirmWithFields: "This button already opens a window for its fields: the question is shown there. There is no second window.",
  question: "Question (optional)",
  who: "Who can click",
  whoHelp: "With no role ticked, everyone who can change the record. With roles ticked, only they can, even if they cannot change it. One must always be able to see the record. An administrator can always click.",
  unknownRole: "Role unknown here",
  unknownRoleHelp: "It does not exist in this environment. Untick it, or create the role you want and tick it.",

  sure: "Are you sure?",
  done: "Done.",

  does: "What it triggers",
  event: "Event",
  noEvent: "No event here. Create one in its module, or in a module that it needs.",
  condition: "Only if",
  noCondition: "Always",
  otherwise: "Otherwise, show",
  values: "What the event carries",
  valuesHelp: "The record shown and the person who clicks are always passed on.",
  noFields: "The record shown and the person who clicks. This event has no other field.",
  modes: {
    empty: "Leave empty",
    ask: "Ask the person",
    constant: "Fixed value",
    copy: "Copied from a record",
    text: "Text to compose",
  },
  askedThen: "A window will ask for it when someone clicks.",
  leftEmpty: "The event will leave without this field.",
  effect: "Its only effect",
  sends: (event) => `It triggers the event “${event}”.`,
  changesNothing: "It changes nothing on the record.",
  workflow: (name) => `Workflow “${name}”`,
  automation: (name) => `Automation “${name}”`,
  starts: "start",
  atStep: (step) => `step “${step}”`,
  unheard: "Nothing listens to this event for now. The button still works: the click shows in the history of the record.",

  asks: "Fields asked for",
  roles: (count) => (count === 1 ? "1 role" : `${count} roles`),
};
export default texts;
