/** What members get in one go, and how to choose it. */
import type { Texts } from "../index.ts";
import { number } from "../words.ts";

const profiles: Texts["profiles"] = {
  title: "Profili",
  intro: (tenant) =>
    `Che cosa riceve ogni persona che lavora in ${tenant}. Un profilo dà un ruolo, a volte un team, e si sceglie in «Membri».`,
  create: "Crea un profilo",
  example: "Esempio: Commerciale esterno",
  role: "Ruolo",
  roleHelp: "Che cosa permette di fare. I ruoli si impostano in «Ruoli».",
  team: "Team",
  teamHelp: "Quello delle persone che hanno questo profilo. I team si impostano in «Team».",
  noTeam: "Nessun team",
  onlyPresets: "Questo profilo c'è sempre: cambiano solo i suoi preset.",
  appliesTo: (count) =>
    count === 1
      ? "Le modifiche si applicheranno subito alla persona che ha questo profilo."
      : `Le modifiche si applicheranno subito alle ${number(count)} persone che hanno questo profilo.`,
  submit: "Crea il profilo",
  askDeletion: "Elimina il profilo…",
  delete: "Elimina il profilo",
  /** The next profile is chosen just below. */
  successor: (count) =>
    count === 1
      ? "La persona che ha questo profilo passerà a"
      : `Le ${number(count)} persone che hanno questo profilo passeranno a`,
  successorOfOthers: "Gli inviti in attesa e gli accessi revocati con questo profilo passeranno a",
  changesAtOnce: "I diritti cambieranno subito.",
  othersToo: "Anche gli inviti in attesa e gli accessi revocati seguono.",
  unused: "Nessuno ha questo profilo.",
};
export default profiles;
