/** What members get in one go, and how to choose it. */
import type { Texts } from "../index.ts";
import { number } from "../words.ts";

const profiles: Texts["profiles"] = {
  title: "Profile",
  intro: (tenant) =>
    `Was jede Person erhält, die bei ${tenant} arbeitet. Ein Profil gibt eine Rolle, manchmal ein Team, und wird unter „Mitglieder“ gewählt.`,
  create: "Profil erstellen",
  example: "Beispiel: Außendienst",
  role: "Rolle",
  roleHelp: "Was es erlaubt. Rollen legen Sie unter „Rollen“ fest.",
  team: "Team",
  teamHelp: "Das der Personen mit diesem Profil. Teams legen Sie unter „Teams“ fest.",
  noTeam: "Kein Team",
  onlyPresets: "Dieses Profil ist immer da: Nur seine Presets lassen sich ändern.",
  appliesTo: (count) =>
    count === 1
      ? "Ihre Änderungen gelten sofort für die Person mit diesem Profil."
      : `Ihre Änderungen gelten sofort für die ${number(count)} Personen mit diesem Profil.`,
  submit: "Profil erstellen",
  askDeletion: "Profil löschen…",
  delete: "Profil löschen",
  /** The next profile is chosen just below. */
  successor: (count) =>
    count === 1
      ? "Die Person mit diesem Profil wechselt zu"
      : `Die ${number(count)} Personen mit diesem Profil wechseln zu`,
  successorOfOthers: "Offene Einladungen und entzogene Zugänge mit diesem Profil wechseln zu",
  changesAtOnce: "Die Rechte ändern sich sofort.",
  othersToo: "Offene Einladungen und entzogene Zugänge wechseln mit.",
  unused: "Niemand hat dieses Profil.",
};
export default profiles;
