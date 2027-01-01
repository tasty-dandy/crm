/** What a person lets applications and agents do for them. */
import type { Texts } from "../index.ts";

const access: Texts["access"] = {
  title: "Acceso API",
  intro: (tenant) =>
    `Lo que usted permite que una aplicación o un agente haga en su lugar en ${tenant}. Un perfil de acceso nunca supera sus propios permisos.`,
  mine: "Mis perfiles de acceso",
  create: "Nuevo perfil de acceso",
  empty: "Ningún perfil de acceso",
  emptyHelp: "Un perfil de acceso indica lo que una aplicación o un agente puede hacer en su lugar. Nunca supera sus propios permisos. Cree uno o varios, y reutilícelos.",
  example: "Ejemplo: Solo lectura",
  choose: "Solo ve sus propios permisos. Desmarque los que la aplicación no deba tener.",
  missing: "«–»: no tiene este permiso, así que no puede darlo.",
  notYours: "no tiene este permiso",
  noRight: "Su rol todavía no le da ningún permiso que poner en un perfil de acceso.",
  lost: (count, rights) =>
    count === 1
      ? `Ya no tiene este permiso: ${rights}. No tiene efecto, y volverá a funcionar si se lo devuelven.`
      : `Ya no tiene estos permisos: ${rights}. No tienen efecto, y volverán a funcionar si se los devuelven.`,
  gained: (count, rights) =>
    count === 1
      ? `Desde entonces ha recibido un nuevo permiso: ${rights}. No está marcado.`
      : `Desde entonces ha recibido nuevos permisos: ${rights}. No están marcados.`,
  submit: "Crear el perfil de acceso",
  askDeletion: "Eliminar el perfil de acceso…",
  delete: "Eliminar el perfil de acceso",
  unused: "Ninguna conexión lo utiliza.",
  toOpen: "Para crear perfiles de acceso",
};

export default access;
