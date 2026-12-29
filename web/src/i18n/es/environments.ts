import type { Texts } from "../index.ts";

const environments: Texts["environments"] = {
  title: "Entornos",
  production: "Producción",
  productionHelp: (connection) => `Donde trabaja su equipo. Conexión: ${connection}.`,
  noVersion: "Sin versión",
  version: (number: number, name: string) => `v${number} · ${name}`,
  firstVersion: "Primeros ajustes",
  waiting: "Pendiente de envío al repositorio git",
  why: "Guardar cada versión de sus ajustes",
  whyHelp: "Vincule un repositorio git: el CRM guardará en él las versiones de sus ajustes. Hace falta uno para probar ajustes aparte, sin tocar la producción.",
  neverRecords: "Sus cuentas y contactos nunca van allí.",
  link: "Vincular un repositorio git",
  editing: "Modificar el repositorio git",
  formHelp: "Cree un repositorio vacío y privado en GitHub, GitLab u otro servicio, y luego una clave de acceso que pueda escribir en él.",
  url: "Dirección del repositorio",
  urlExample: "Ejemplo: https://github.com/norelia/ajustes-crm",
  key: "Clave de acceso",
  keyHelp: "No volverá a mostrarse nunca.",
  keyKept: "Déjela vacía para conservar la guardada.",
  username: "Nombre de usuario",
  usernameHelp: "Solo si su servicio pide uno junto con la clave.",
  checkAndLink: "Comprobar y vincular",
  checkAndSave: "Comprobar y guardar",
  repository: "Repositorio git",
  checkedOn: (when) => `Comprobado: ${when}.`,
  check: "Comprobar",
  broken: "El repositorio git ya no responde como se esperaba",
  workGoesOn: "Su equipo puede seguir trabajando.",
};

export default environments;
