/** What people may do in a company, and how to choose it. */
import type { Texts } from "../index.ts";
import { number, plural } from "../words.ts";

const roles: Texts["roles"] = {
  title: "Rollen",
  intro: (tenant) =>
    `Was die Einzelnen bei ${tenant} tun können. Die Rolle einer Person wählen Sie unter „Mitglieder“.`,
  create: "Rolle erstellen",
  example: "Beispiel: Vertrieb",
  allows: "Was sie erlaubt",
  /** What is done with the records of a type, after its name and at the top of a column. */
  read: "ansehen",
  write: "anlegen und bearbeiten",
  archive: "archivieren",
  everything: "alles",
  nothing: "Erlaubt noch nichts.",
  always: "Immer vorhanden",
  people: (count) =>
    count ? plural(count, "Person", "Personen") : "Niemand",
  appliesTo: (count) =>
    count === 1
      ? "Ihre Änderungen gelten sofort für die Person mit dieser Rolle."
      : `Ihre Änderungen gelten sofort für die ${number(count)} Personen mit dieser Rolle.`,
  submit: "Rolle erstellen",
  askDeletion: "Rolle löschen…",
  delete: "Rolle löschen",
  /** The next role is chosen just below. */
  successor: (count) =>
    count === 1
      ? "Die Person mit dieser Rolle wechselt zu"
      : `Die ${number(count)} Personen mit dieser Rolle wechseln zu`,
  successorOfOthers: "Offene Einladungen und entzogene Zugänge mit dieser Rolle wechseln zu",
  changesAtOnce: "Die Rechte ändern sich sofort.",
  othersToo: "Offene Einladungen und entzogene Zugänge wechseln mit.",
  unused: "Niemand hat diese Rolle.",
};
export default roles;
