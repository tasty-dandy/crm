/** A field that the CRM fills in with a number: its counter, and the rule that writes it. */
import type fr from "../fr/numbers.ts";
import { plural } from "../words.ts";

export default {
  next: "Prossimo numero, qui",
  advance: "Far avanzare",
  advanceTitle: "Far avanzare il contatore",
  example: (name) => `Esempio con «${name}»`,
  exampleAlone: "Esempio",
  free: "Provare non consuma alcun numero.",
  nothing: "Niente: la regola non dà alcun numero.",
  same: "Questa regola non conta: due schede avranno lo stesso numero, e la seconda sarà rifiutata.",
  all: "Tutti i contatori",
  none: "Nessun contatore",
  detail: (next) => `prossimo: ${next}`,
  given: "Dato al salvataggio. Sola lettura.",
  later: "Dato al salvataggio",
  mark: (name) => `Numerare «${name}»?`,
  marked: (count) => `${plural(count, "scheda esiste già. Riceverà un numero", "schede esistono già. Riceveranno un numero, nell'ordine di creazione")}.`,
  go: "Continua",
} satisfies typeof fr;
