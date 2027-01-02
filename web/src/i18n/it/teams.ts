/** The teams of a company, and who is in them. */
import type { Texts } from "../index.ts";
import { number } from "../words.ts";

const teams: Texts["teams"] = {
  title: "Team",
  intro: (tenant) =>
    `I team di ${tenant}. Ognuno è in quello del proprio profilo. Il team non cambia ciò che si può fare.`,
  create: "Crea un team",
  example: "Esempio: Team Nord",
  nameHelp: "Le persone vi entrano con il loro profilo, in «Profili».",
  noProfile: "Nessun profilo ha questo team",
  submit: "Crea il team",
  askDeletion: "Elimina il team…",
  delete: "Elimina il team",
  leaves: (count) =>
    count === 1
      ? "Il profilo che ha questo team non ne avrà più. I diritti non cambiano."
      : `I ${number(count)} profili che hanno questo team non ne avranno più. I diritti non cambiano.`,
  unused: "Nessun profilo ha questo team.",
  chosenOn: (records) => `Questo team è scelto su ${records}.`,
  replacement: "Team che lo sostituisce",
  noReplacement: "Nessuno",
};
export default teams;
