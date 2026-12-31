/** What each company puts on its screens. */
import type { Texts } from "../index.ts";
import { number, plural } from "../words.ts";

const widgets: Texts["widgets"] = {
  /** Instead of what a widget shows. */
  nothing: "Nada que mostrar.",
  notShown: "No se ha podido mostrar este widget.",
  tabs: "Pestañas",
  shown: (shown, total) => `${number(shown)} de ${number(total)}`,
  stepsDone: (done, total) => `${number(done)} de ${plural(total, "paso hecho", "pasos hechos")}`,
  /** After the name of a step, for those who do not see its colour. */
  states: { done: "(hecho)", now: "(por hacer ahora)", later: "(todavía no)" },
};

export default widgets;
