/** What people may do in a company, and how to choose it. */
import type { Texts } from "../index.ts";
import { number, plural } from "../words.ts";

const roles: Texts["roles"] = {
  title: "Ruoli",
  intro: (tenant) =>
    `Che cosa può fare ognuno in ${tenant}. Un ruolo si dà a un profilo, e un profilo a ogni membro.`,
  create: "Crea un ruolo",
  example: "Esempio: Commerciale",
  allows: "Che cosa permette",
  /** What is done with the records of a type, after its name and at the top of a column. */
  read: "vedere",
  write: "creare e modificare",
  archive: "archiviare",
  merge: "unire",
  /** Where a part of a record cannot be archived on its own. */
  asRecord: "con la scheda",
  /** Which records a role lets see: after the name of a type, its choices, and in one line. */
  seen: "schede visibili",
  scopes: { all: "Tutte", team: "Quelle del team", own: "Le proprie" },
  limits: { team: "schede del team", own: "le proprie schede" },
  scopeHelp:
    "«Quelle del team»: le schede il cui responsabile è nello stesso team. Il team viene dal profilo. Senza team, ognuno vede solo le proprie schede. Una scheda senza responsabile è vista solo da chi le vede tutte.",
  newObjects: "All'inizio, solo l'amministratore vede un nuovo oggetto o una nuova pagina. Li apre ai ruoli che sceglie.",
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
      ? "Il profilo che ha questo ruolo passerà a"
      : `I ${number(count)} profili che hanno questo ruolo passeranno a`,
  changesAtOnce: "I diritti cambieranno subito.",
  unused: "Nessun profilo ha questo ruolo.",
  used: (names) => `Queste impostazioni usano questo ruolo: ${names.join(", ")}. Lo tolga prima dai loro pulsanti.`,
};
export default roles;
