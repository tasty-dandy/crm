import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const retention: Texts["retention"] = {
  title: "Per quanto tempo si conservano le schede",
  intro: "Poi i campi «GDPR» vengono svuotati e la scheda archiviata. Viene annunciato 30 giorni prima.",
  type: "Tipo di scheda",
  kept: "Durata",
  since: "A partire da",
  soon: "Presto interessate",
  actions: "Impostazione",
  years: (years) => plural(years, "anno", "anni"),
  noLimit: "Senza limite",
  lastActivity: "Ultima attività",
  none: "Nessuna",
  records: (count) => plural(count, "scheda", "schede"),
  personal: (count) => plural(count, "campo «GDPR»", "campi «GDPR»"),
  archived: "Archiviato",
  set: "Impostare in Moduli",
  setFor: (name) => `Impostare in Moduli: ${name}`,
  see: (name, count) =>
    `${name}: ${plural(count, "scheda presto interessata", "schede presto interessate")}`,
  told: (count, empties) => {
    const done = empties ? "anonimizzat" : "archiviat";
    return `${plural(count, "scheda", "schede")} presto ${done}${count > 1 ? "e" : "a"}. Senza intervenire, accade alla data indicata.`;
  },
  nobody: "Nessuna scheda. Una scheda appare qui 30 giorni prima.",
  activityOn: (day) => `Ultima attività il ${day}.`,
  dateOn: (name, day) => `${name}: ${day}.`,
  dueOn: (day, empties) =>
    empties ? `Anonimizzata il ${day}.` : `Archiviata il ${day}.`,
  endless: (count) =>
    `Questo oggetto ha ${plural(count, "campo «GDPR»", "campi «GDPR»")} e nessuna durata. La legge richiede una durata limitata.`,
  more: (count) => plural(count, "scheda in più", "schede in più"),
  from: (count, day, empties) => {
    const done = empties ? "anonimizzat" : "archiviat";
    return count > 1 ? `saranno ${done}e a partire dal ${day}.` : `sarà ${done}a a partire dal ${day}.`;
  },
  undated: (count, date) =>
    count > 1
      ? `${plural(count, "", "schede")} non hanno «${date}»: si conservano finché è vuota.`
      : `1 scheda non ha «${date}»: si conserva finché è vuota.`,
  sooner: "Schede conservate meno a lungo",
  by: (when, person) =>
    person ? `Anonimizzata il ${when} da ${person}.` : `Anonimizzata il ${when}.`,
  closed: "Questa scheda non si può più modificare.",
};
export default retention;
