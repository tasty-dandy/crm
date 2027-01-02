import type { WorkflowDelayUnit } from "../../api/types/WorkflowDelayUnit.ts";
import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const units: Record<WorkflowDelayUnit, [string, string]> = {
  minute: ["minuto", "minutos"],
  hour: ["hora", "horas"],
  day: ["día", "días"],
};
export const time = (amount: number, unit: WorkflowDelayUnit) => plural(amount, ...units[unit]);

const coming: Texts["coming"] = {
  tab: "Próximamente",
  tomorrow: "Mañana",
  near: (when, day) => `${when}, ${day}`,
  late: "Con retraso",
  held: "Se está aplicando una versión de los ajustes. Nada sale hasta que termine.",
  help: "Si la fecha cambia en la ficha, la salida se desplaza sola. Una vez que ha salido, deja esta lista y se encuentra en el registro.",
  empty: "No hay nada previsto",
  emptyHelp: "Un evento puede salir solo en una fecha. Se ajusta en un módulo, en el evento, en «Lo que lo activa».",
  none: "Ninguna salida coincide",
  noneHelp: "Pruebe con otros filtros.",
  more: "Ver las salidas siguientes",
  open: (event, record) => `Ver el detalle: ${event}, ${record}`,
  gone: "Esta ficha ya no existe",
  because: "Previsto porque",
  onlyIf: "Solo si",
  time: "Hora",
  at: (time, zone) => `${time}, hora de ${zone}`,
  launches: "Lo que iniciará",
  launchesNothing: "Nada escucha este evento",
  setIn: "Ajustado en",
  date: "Fecha",
  isOn: (date, day) => `«${date}» es el ${day}`,
  guard: (name) => `«${name}», comprobado en el momento de salida`,
  inEvent: (module, event) => `Módulo «${module}», evento «${event}»`,
  inAutomation: (module, automation) => `Módulo «${module}», automatismo «${automation}»`,
  inWorkflow: (module, workflow) => `Módulo «${module}», workflow «${workflow}»`,
  deleted: (setting) => `${setting}, eliminado desde entonces`,
  goesOn: (automation) => `Continuación del automatismo «${automation}»`,
  anyAutomation: "Continuación de un automatismo",
  service: "Servicio",
  expiration: {
    any: "Vencimiento de una etapa",
    title: (workflow) => `Vencimiento de una etapa del workflow «${workflow}»`,
    source: (step) => `Etapa: ${step}`,
    delay: (amount, unit) => `${time(amount, unit)} después de entrar en la etapa`,
    because: (amount, unit, step) => `La ficha lleva ${time(amount, unit)} en la etapa «${step}»`,
    goesTo: (step) => `Paso a «${step}»`,
  },
  timed: {
    any: "Acción programada de una etapa",
    title: (workflow) => `Acción programada del workflow «${workflow}»`,
  },
  waits: {
    started: (amount, unit, service) => `${time(amount, unit)} después del inicio de «${service}»`,
    succeeded: (amount, unit, service) => `${time(amount, unit)} después de «${service}»`,
    failed: (amount, unit, service) => `${time(amount, unit)} después del error de «${service}»`,
    start: (amount, unit) => `${time(amount, unit)} después de su inicio`,
  },
  asksToWait: (wait) => `El automatismo espera: ${wait}`,
  next: (service) => `Servicio «${service}»`,
  ends: "Fin del automatismo",
};

export default coming;
