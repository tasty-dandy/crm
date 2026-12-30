/** What each company puts on its screens. */
import type { Texts } from "../index.ts";
import { number, plural } from "../words.ts";

const widgets: Texts["widgets"] = {
  /** Instead of what a widget shows. */
  nothing: "Nichts anzuzeigen.",
  notShown: "Dieses Widget konnte nicht angezeigt werden.",
  tabs: "Reiter",
  shown: (shown, total) => `${number(shown)} von ${number(total)}`,
  stepsDone: (done, total) => `${number(done)} von ${plural(total, "Schritt", "Schritten")} erledigt`,
  /** After the name of a step, for those who do not see its colour. */
  states: { done: "(erledigt)", now: "(jetzt zu erledigen)", later: "(noch nicht)" },
};

export default widgets;
