/** What people may do in a company, and how to choose it. */
import type { Texts } from "../index.ts";
import { number, plural } from "../words.ts";

const roles: Texts["roles"] = {
  title: "Roles",
  intro: (tenant) =>
    `Lo que cada uno puede hacer en ${tenant}. El rol de una persona se elige en «Miembros».`,
  create: "Crear un rol",
  example: "Ejemplo: Comercial",
  allows: "Lo que permite",
  /** What is done with the records of a type, after its name and at the top of a column. */
  read: "ver",
  write: "crear y modificar",
  archive: "archivar",
  everything: "todo",
  nothing: "Todavía no permite nada.",
  always: "Siempre presente",
  people: (count) =>
    count ? plural(count, "persona", "personas") : "Nadie",
  appliesTo: (count) =>
    count === 1
      ? "Sus cambios se aplicarán de inmediato a la persona que tiene este rol."
      : `Sus cambios se aplicarán de inmediato a las ${number(count)} personas que tienen este rol.`,
  submit: "Crear el rol",
  askDeletion: "Eliminar el rol…",
  delete: "Eliminar el rol",
  /** The next role is chosen just below. */
  successor: (count) =>
    count === 1
      ? "La persona que tiene este rol pasará a"
      : `Las ${number(count)} personas que tienen este rol pasarán a`,
  successorOfOthers: "Las invitaciones pendientes y los accesos retirados con este rol pasarán a",
  changesAtOnce: "Sus derechos cambiarán de inmediato.",
  othersToo: "Las invitaciones pendientes y los accesos retirados también cambian.",
  unused: "Nadie tiene este rol.",
};
export default roles;
