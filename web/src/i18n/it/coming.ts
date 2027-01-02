import type { WorkflowDelayUnit } from "../../api/types/WorkflowDelayUnit.ts";
import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const units: Record<WorkflowDelayUnit, [string, string]> = {
  minute: ["minuto", "minuti"],
  hour: ["ora", "ore"],
  day: ["giorno", "giorni"],
};
export const time = (amount: number, unit: WorkflowDelayUnit) => plural(amount, ...units[unit]);

const coming: Texts["coming"] = {
  tab: "In arrivo",
  tomorrow: "Domani",
  near: (when, day) => `${when}, ${day}`,
  late: "In ritardo",
  held: "Una versione delle impostazioni è in corso di applicazione. Nulla parte prima della fine.",
  help: "Se la data cambia nella scheda, la partenza si sposta da sola. Una volta partita, lascia questo elenco e si ritrova nel registro.",
  empty: "Nulla è previsto",
  emptyHelp: "Un evento può partire da solo a una data. Si imposta in un modulo, sull'evento, sotto «Che cosa lo attiva».",
  none: "Nessuna partenza corrisponde",
  noneHelp: "Provi altri filtri.",
  more: "Vedere le partenze successive",
  open: (event, record) => `Vedere il dettaglio: ${event}, ${record}`,
  gone: "Questa scheda non esiste più",
  because: "Previsto perché",
  onlyIf: "Solo se",
  time: "Ora",
  at: (time, zone) => `${time}, ora di ${zone}`,
  launches: "Cosa avvierà",
  launchesNothing: "Nulla ascolta questo evento",
  setIn: "Impostato in",
  date: "Data",
  isOn: (date, day) => `«${date}» è il ${day}`,
  guard: (name) => `«${name}», verificato al momento della partenza`,
  inEvent: (module, event) => `Modulo «${module}», evento «${event}»`,
  inAutomation: (module, automation) => `Modulo «${module}», automatismo «${automation}»`,
  inWorkflow: (module, workflow) => `Modulo «${module}», workflow «${workflow}»`,
  deleted: (setting) => `${setting}, eliminato nel frattempo`,
  goesOn: (automation) => `Seguito dell'automatismo «${automation}»`,
  anyAutomation: "Seguito di un automatismo",
  service: "Servizio",
  expiration: {
    any: "Scadenza di una fase",
    title: (workflow) => `Scadenza di una fase del workflow «${workflow}»`,
    source: (step) => `Fase: ${step}`,
    delay: (amount, unit) => `${time(amount, unit)} dopo l'ingresso nella fase`,
    because: (amount, unit, step) => `La scheda è da ${time(amount, unit)} nella fase «${step}»`,
    goesTo: (step) => `Passaggio a «${step}»`,
  },
  timed: {
    any: "Azione programmata di una fase",
    title: (workflow) => `Azione programmata del workflow «${workflow}»`,
  },
  waits: {
    started: (amount, unit, service) => `${time(amount, unit)} dopo l'avvio di «${service}»`,
    succeeded: (amount, unit, service) => `${time(amount, unit)} dopo «${service}»`,
    failed: (amount, unit, service) => `${time(amount, unit)} dopo l'errore di «${service}»`,
    start: (amount, unit) => `${time(amount, unit)} dopo il suo inizio`,
  },
  asksToWait: (wait) => `L'automatismo attende: ${wait}`,
  next: (service) => `Servizio «${service}»`,
  ends: "Fine dell'automatismo",
};

export default coming;
