import type { WorkflowDelayUnit } from "../../api/types/WorkflowDelayUnit.ts";
import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const units: Record<WorkflowDelayUnit, [string, string]> = {
  minute: ["minute", "minutes"],
  hour: ["hour", "hours"],
  day: ["day", "days"],
};
export const time = (amount: number, unit: WorkflowDelayUnit) => plural(amount, ...units[unit]);

const coming: Texts["coming"] = {
  tab: "Coming up",
  tomorrow: "Tomorrow",
  near: (when, day) => `${when}, ${day}`,
  late: "Late",
  held: "A version of the settings is being applied. Nothing leaves until this is over.",
  help: "If the date changes on the record, the departure moves by itself. Once gone, it leaves this list and is found in the journal.",
  empty: "Nothing is planned",
  emptyHelp: "An event can leave by itself at a date. This is set in a module, on the event, under “What triggers it”.",
  none: "No departure matches",
  noneHelp: "Try other filters.",
  more: "See the next departures",
  open: (event, record) => `See the details: ${event}, ${record}`,
  gone: "This record no longer exists",
  because: "Planned because",
  onlyIf: "Only if",
  time: "Time",
  at: (time, zone) => `${time}, ${zone} time`,
  launches: "What it will start",
  launchesNothing: "Nothing listens to this event",
  setIn: "Set in",
  date: "Date",
  isOn: (date, day) => `“${date}” is ${day}`,
  guard: (name) => `“${name}”, checked at the time of departure`,
  inEvent: (module, event) => `Module “${module}”, event “${event}”`,
  inAutomation: (module, automation) => `Module “${module}”, automation “${automation}”`,
  inWorkflow: (module, workflow) => `Module “${module}”, workflow “${workflow}”`,
  deleted: (setting) => `${setting}, deleted since`,
  goesOn: (automation) => `Next step of the automation “${automation}”`,
  anyAutomation: "Next step of an automation",
  service: "Service",
  expiration: {
    any: "Expiry of a step",
    title: (workflow) => `Expiry of a step of the workflow “${workflow}”`,
    source: (step) => `Step: ${step}`,
    delay: (amount, unit) => `${time(amount, unit)} after entering the step`,
    because: (amount, unit, step) => `The record stayed ${time(amount, unit)} at the step “${step}”`,
    goesTo: (step) => `On to “${step}”`,
  },
  timed: {
    any: "Scheduled action of a step",
    title: (workflow) => `Scheduled action of the workflow “${workflow}”`,
  },
  waits: {
    started: (amount, unit, service) => `${time(amount, unit)} after “${service}” started`,
    succeeded: (amount, unit, service) => `${time(amount, unit)} after “${service}”`,
    failed: (amount, unit, service) => `${time(amount, unit)} after the error of “${service}”`,
    start: (amount, unit) => `${time(amount, unit)} after it started`,
  },
  asksToWait: (wait) => `The automation is waiting: ${wait}`,
  next: (service) => `Service “${service}”`,
  ends: "End of the automation",
};

export default coming;
