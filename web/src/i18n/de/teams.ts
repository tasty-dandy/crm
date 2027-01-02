/** The teams of a company, and who is in them. */
import type { Texts } from "../index.ts";
import { number } from "../words.ts";

const teams: Texts["teams"] = {
  title: "Teams",
  intro: (tenant) =>
    `Die Teams von ${tenant}. Jede Person gehört zum Team ihres Profils. Das Team ändert nichts an den Rechten.`,
  create: "Team erstellen",
  example: "Beispiel: Team Nord",
  nameHelp: "Personen kommen über ihr Profil dazu, unter „Profile“.",
  noProfile: "Kein Profil hat dieses Team",
  submit: "Team erstellen",
  askDeletion: "Team löschen…",
  delete: "Team löschen",
  leaves: (count) =>
    count === 1
      ? "Das Profil mit diesem Team hat dann keines mehr. Die Rechte ändern sich nicht."
      : `Die ${number(count)} Profile mit diesem Team haben dann keines mehr. Die Rechte ändern sich nicht.`,
  unused: "Kein Profil hat dieses Team.",
  chosenOn: (records) => `Dieses Team ist gewählt bei: ${records}.`,
  replacement: "Team, das es ersetzt",
  noReplacement: "Keines",
};
export default teams;
