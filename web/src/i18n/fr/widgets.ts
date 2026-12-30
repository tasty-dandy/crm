/** What each company puts on its screens. */
import { number, plural } from "../words.ts";

export default {
  /** Instead of what a widget shows. */
  nothing: "Rien à afficher.",
  notShown: "Ce widget n'a pas pu s'afficher.",
  tabs: "Onglets",
  shown: (shown: number, total: number) => `${number(shown)} sur ${number(total)}`,
  stepsDone: (done: number, total: number) => `${plural(done, "étape", "étapes")} sur ${number(total)} ${done < 2 ? "traitée" : "traitées"}`,
  /** After the name of a step, for those who do not see its colour. */
  states: { done: "(fait)", now: "(à faire maintenant)", later: "(pas encore)" },
};
