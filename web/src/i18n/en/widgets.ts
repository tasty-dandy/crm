/** What each company puts on its screens. */
import type { Texts } from "../index.ts";
import { number, plural } from "../words.ts";

const widgets: Texts["widgets"] = {
  /** Instead of what a widget shows. */
  nothing: "Nothing to show.",
  notShown: "This widget could not be shown.",
  tabs: "Tabs",
  shown: (shown, total) => `${number(shown)} of ${number(total)}`,
  stepsDone: (done, total) => `${number(done)} of ${plural(total, "step", "steps")} done`,
  /** After the name of a step, for those who do not see its colour. */
  states: { done: "(done)", now: "(to do now)", later: "(not yet)" },
};

export default widgets;
