import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const retention: Texts["retention"] = {
  title: "Cuánto tiempo se conservan las fichas",
  intro: "Después, los campos «RGPD» se vacían y la ficha se archiva. Se avisa 30 días antes.",
  type: "Tipo de ficha",
  kept: "Plazo",
  since: "A partir de",
  soon: "Próximamente afectadas",
  actions: "Ajuste",
  years: (years) => plural(years, "año", "años"),
  noLimit: "Sin límite",
  lastActivity: "Última actividad",
  none: "Ninguna",
  records: (count) => plural(count, "ficha", "fichas"),
  personal: (count) => plural(count, "campo «RGPD»", "campos «RGPD»"),
  archived: "Archivado",
  set: "Ajustar en Módulos",
  setFor: (name) => `Ajustar en Módulos: ${name}`,
  see: (name, count) =>
    `${name}: ${plural(count, "ficha próximamente afectada", "fichas próximamente afectadas")}`,
  told: (count, empties) => {
    const done = empties ? "anonimizará" : "archivará";
    return count > 1
      ? `${plural(count, "", "fichas")} se ${done}n próximamente. Si no se hace nada, será en la fecha indicada.`
      : `1 ficha se ${done} próximamente. Si no se hace nada, será en la fecha indicada.`;
  },
  nobody: "Ninguna ficha. Una ficha aparece aquí 30 días antes.",
  activityOn: (day) => `Última actividad el ${day}.`,
  dateOn: (name, day) => `${name}: ${day}.`,
  dueOn: (day, empties) =>
    empties ? `Se anonimizará el ${day}.` : `Se archivará el ${day}.`,
  endless: (count) =>
    `Este objeto tiene ${plural(count, "campo «RGPD»", "campos «RGPD»")} y ningún plazo. La ley exige un plazo limitado.`,
  more: (count) => plural(count, "ficha más", "fichas más"),
  from: (count, day, empties) => {
    const done = empties ? "anonimizará" : "archivará";
    return `se ${done}${count > 1 ? "n" : ""} a partir del ${day}.`;
  },
  undated: (count, date) =>
    count > 1
      ? `${plural(count, "", "fichas")} no tienen «${date}»: se conservan mientras esté vacío.`
      : `1 ficha no tiene «${date}»: se conserva mientras esté vacío.`,
  sooner: "Fichas conservadas menos tiempo",
  by: (when, person) =>
    person ? `Anonimizada el ${when} por ${person}.` : `Anonimizada el ${when}.`,
  closed: "Esta ficha ya no se puede modificar.",
};
export default retention;
