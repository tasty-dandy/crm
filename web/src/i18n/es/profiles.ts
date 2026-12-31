/** What members get in one go, and how to choose it. */
import type { Texts } from "../index.ts";
import { number } from "../words.ts";

const profiles: Texts["profiles"] = {
  title: "Perfiles",
  intro: (tenant) =>
    `Lo que recibe cada persona que trabaja en ${tenant}. Un perfil da un rol, a veces un equipo, y se elige en «Miembros».`,
  create: "Crear un perfil",
  example: "Ejemplo: Comercial de campo",
  role: "Rol",
  roleHelp: "Lo que permite hacer. Los roles se ajustan en «Roles».",
  team: "Equipo",
  teamHelp: "El de las personas que tienen este perfil. Los equipos se ajustan en «Equipos».",
  noTeam: "Ningún equipo",
  onlyPresets: "Este perfil siempre está: solo cambian sus presets.",
  appliesTo: (count) =>
    count === 1
      ? "Sus cambios se aplicarán de inmediato a la persona que tiene este perfil."
      : `Sus cambios se aplicarán de inmediato a las ${number(count)} personas que tienen este perfil.`,
  submit: "Crear el perfil",
  askDeletion: "Eliminar el perfil…",
  delete: "Eliminar el perfil",
  /** The next profile is chosen just below. */
  successor: (count) =>
    count === 1
      ? "La persona que tiene este perfil pasará a"
      : `Las ${number(count)} personas que tienen este perfil pasarán a`,
  successorOfOthers: "Las invitaciones pendientes y los accesos retirados con este perfil pasarán a",
  changesAtOnce: "Sus derechos cambiarán de inmediato.",
  othersToo: "Las invitaciones pendientes y los accesos retirados también cambian.",
  unused: "Nadie tiene este perfil.",
};
export default profiles;
