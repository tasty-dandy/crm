/** What each company puts on its screens. */
import type { Texts } from "../index.ts";
import { number, plural } from "../words.ts";

const widgets: Texts["widgets"] = {
  /** Instead of what a widget shows. */
  nothing: "Niente da mostrare.",
  notShown: "Non è stato possibile mostrare questo widget.",
  tabs: "Linguette",
  shown: (shown, total) => `${number(shown)} di ${number(total)}`,
  stepsDone: (done, total) => `${number(done)} di ${plural(total, "passaggio completato", "passaggi completati")}`,
  /** After the name of a step, for those who do not see its colour. */
  states: { done: "(fatto)", now: "(da fare ora)", later: "(non ancora)" },
};

export default widgets;
