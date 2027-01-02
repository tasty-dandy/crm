/** What people may do in a company, and how to choose it. */
import type { Texts } from "../index.ts";
import { number, plural } from "../words.ts";

const roles: Texts["roles"] = {
  title: "Roles",
  intro: (tenant) =>
    `Lo que cada uno puede hacer en ${tenant}. Un rol se asigna a un perfil, y un perfil a cada miembro.`,
  create: "Crear un rol",
  example: "Ejemplo: Comercial",
  allows: "Lo que permite",
  /** What is done with the records of a type, after its name and at the top of a column. */
  read: "ver",
  write: "crear y modificar",
  archive: "archivar",
  merge: "fusionar",
  /** Where a part of a record cannot be archived on its own. */
  asRecord: "con la ficha",
  /** Which records a role lets see: after the name of a type, its choices, and in one line. */
  seen: "fichas visibles",
  scopes: { all: "Todas", team: "Las del equipo", own: "Las suyas" },
  limits: { team: "fichas del equipo", own: "sus fichas" },
  scopeHelp:
    "«Las del equipo»: las fichas cuyo responsable está en el mismo equipo. El equipo viene del perfil. Sin equipo, cada uno solo ve sus propias fichas. Una ficha sin responsable solo la ven quienes las ven todas.",
  newObjects: "Al principio, solo el administrador ve un objeto nuevo o una página nueva. Los abre a los roles que elija.",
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
      ? "El perfil que tiene este rol pasará a"
      : `Los ${number(count)} perfiles que tienen este rol pasarán a`,
  changesAtOnce: "Sus derechos cambiarán de inmediato.",
  unused: "Ningún perfil tiene este rol.",
  used: (names) => `Estos ajustes usan este rol: ${names.join(", ")}. Quítelo antes de sus botones.`,
};
export default roles;
