/** What people may do in a company, and how to choose it. */
import type { Texts } from "../index.ts";
import { number, plural } from "../words.ts";

const roles: Texts["roles"] = {
  title: "Ruoli",
  intro: (tenant) =>
    `Che cosa può fare ognuno in ${tenant}. Il ruolo di una persona si sceglie in «Membri».`,
  create: "Crea un ruolo",
  example: "Esempio: Commerciale",
  allows: "Che cosa permette",
  /** What is done with the records of a type, after its name and at the top of a column. */
  read: "vedere",
  write: "creare e modificare",
  archive: "archiviare",
  everything: "tutto",
  nothing: "Non permette ancora nulla.",
  always: "Sempre presente",
  people: (count) =>
    count ? plural(count, "persona", "persone") : "Nessuno",
  appliesTo: (count) =>
    count === 1
      ? "Le modifiche si applicheranno subito alla persona che ha questo ruolo."
      : `Le modifiche si applicheranno subito alle ${number(count)} persone che hanno questo ruolo.`,
  submit: "Crea il ruolo",
  askDeletion: "Elimina il ruolo…",
  delete: "Elimina il ruolo",
  /** The next role is chosen just below. */
  successor: (count) =>
    count === 1
      ? "La persona che ha questo ruolo passerà a"
      : `Le ${number(count)} persone che hanno questo ruolo passeranno a`,
  successorOfOthers: "Gli inviti in attesa e gli accessi revocati con questo ruolo passeranno a",
  changesAtOnce: "I diritti cambieranno subito.",
  othersToo: "Anche gli inviti in attesa e gli accessi revocati seguono.",
  unused: "Nessuno ha questo ruolo.",
};
export default roles;
