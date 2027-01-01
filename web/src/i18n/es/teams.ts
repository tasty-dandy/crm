/** The teams of a company, and who is in them. */
import type { Texts } from "../index.ts";
import { number } from "../words.ts";

const teams: Texts["teams"] = {
  title: "Equipos",
  intro: (tenant) =>
    `Los equipos de ${tenant}. Cada persona está en el de su perfil. El equipo no cambia lo que puede hacer.`,
  create: "Crear un equipo",
  example: "Ejemplo: Equipo Norte",
  nameHelp: "Las personas se añaden por su perfil, en «Perfiles».",
  noProfile: "Ningún perfil tiene este equipo",
  submit: "Crear el equipo",
  askDeletion: "Eliminar el equipo…",
  delete: "Eliminar el equipo",
  leaves: (count) =>
    count === 1
      ? "El perfil que tiene este equipo se quedará sin ninguno. Los permisos no cambian."
      : `Los ${number(count)} perfiles que tienen este equipo se quedarán sin ninguno. Los permisos no cambian.`,
  unused: "Ningún perfil tiene este equipo.",
  chosenOn: (records) => `Este equipo está elegido en ${records}.`,
  replacement: "Equipo que lo sustituye",
  noReplacement: "Ninguno",
};
export default teams;
