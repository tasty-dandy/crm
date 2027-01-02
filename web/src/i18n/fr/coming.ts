/** What will leave by itself. */
import type { WorkflowDelayUnit } from "../../api/types/WorkflowDelayUnit.ts";
import { plural } from "../words.ts";

const units: Record<WorkflowDelayUnit, [string, string]> = {
  minute: ["minute", "minutes"],
  hour: ["heure", "heures"],
  day: ["jour", "jours"],
};
/** « 4 jours ». */
export const time = (amount: number, unit: WorkflowDelayUnit) => plural(amount, ...units[unit]);

export default {
  tab: "À venir",
  tomorrow: "Demain",
  /** « Demain, vendredi 1er janvier 2027 ». */
  near: (when: string, day: string) => `${when}, ${day}`,
  late: "En retard",
  held: "Une version des réglages est en cours d'application. Rien ne part avant la fin.",
  help: "Si la date change sur la fiche, le départ se déplace tout seul. Une fois parti, il quitte cette liste et se retrouve dans le journal.",
  empty: "Rien n'est prévu",
  emptyHelp: "Un évènement peut partir seul à une date. Cela se règle dans un module, sur l'évènement, sous « Ce qui le déclenche ».",
  none: "Aucun départ ne correspond",
  noneHelp: "Essayez d'autres filtres.",
  more: "Voir les départs suivants",
  open: (event: string, record: string) => `Voir le détail : ${event}, ${record}`,
  gone: "Cette fiche n'existe plus",
  because: "Prévu parce que",
  onlyIf: "Seulement si",
  time: "Heure",
  at: (time: string, zone: string) => `${time}, heure de ${zone}`,
  launches: "Ce que cela lancera",
  launchesNothing: "Rien n'écoute cet évènement",
  setIn: "Réglé dans",
  date: "Date",
  isOn: (date: string, day: string) => `« ${date} » est le ${day}`,
  guard: (name: string) => `« ${name} », regardé au moment du départ`,
  inEvent: (module: string, event: string) => `Module « ${module} », évènement « ${event} »`,
  inAutomation: (module: string, automation: string) => `Module « ${module} », automatisme « ${automation} »`,
  inWorkflow: (module: string, workflow: string) => `Module « ${module} », workflow « ${workflow} »`,
  deleted: (setting: string) => `${setting}, supprimé depuis`,
  goesOn: (automation: string) => `Suite de l'automatisme « ${automation} »`,
  anyAutomation: "Suite d'un automatisme",
  service: "Service",
  /** A step that expires. */
  expiration: {
    any: "Expiration d'une étape",
    title: (workflow: string) => `Expiration d'une étape du workflow « ${workflow} »`,
    source: (step: string) => `Étape : ${step}`,
    delay: (amount: number, unit: WorkflowDelayUnit) => `${time(amount, unit)} après l'entrée dans l'étape`,
    because: (amount: number, unit: WorkflowDelayUnit, step: string) => `La fiche est restée ${time(amount, unit)} à l'étape « ${step} »`,
    goesTo: (step: string) => `Passage à « ${step} »`,
  },
  timed: {
    any: "Action programmée d'une étape",
    title: (workflow: string) => `Action programmée du workflow « ${workflow} »`,
  },
  waits: {
    started: (amount: number, unit: WorkflowDelayUnit, service: string) => `${time(amount, unit)} après le départ de « ${service} »`,
    succeeded: (amount: number, unit: WorkflowDelayUnit, service: string) => `${time(amount, unit)} après « ${service} »`,
    failed: (amount: number, unit: WorkflowDelayUnit, service: string) => `${time(amount, unit)} après l'erreur de « ${service} »`,
    start: (amount: number, unit: WorkflowDelayUnit) => `${time(amount, unit)} après son début`,
  },
  asksToWait: (wait: string) => `L'automatisme attend : ${wait}`,
  next: (service: string) => `Service « ${service} »`,
  ends: "Fin de l'automatisme",
};
