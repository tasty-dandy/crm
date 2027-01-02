/** Registries where modules take services written in Rust. */
import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const registries: Texts["registries"] = {
  title: "Registros",
  intro:
    "Los módulos de todas las empresas pueden tomar de ahí servicios en Rust. Nada viene de otro sitio.",
  add: "Autorizar un registro",
  none: "Ningún registro autorizado",
  noneHelp:
    "Un registro es el lugar donde los desarrolladores publican sus servicios en Rust. Autorice uno para que los módulos puedan usarlos.",
  address: "Dirección",
  access: "Acceso",
  usedBy: "Usado por",
  public: "Público",
  keyKept: "Clave guardada",
  withKey: "Con una clave",
  services: (count) =>
    count === 0 ? "Ningún servicio" : plural(count, "servicio", "servicios"),
  silent: (count) =>
    plural(
      count,
      "empresa no responde: sus servicios no se cuentan.",
      "empresas no responden: sus servicios no se cuentan.",
    ),
  nameHelp: "Las empresas verán este nombre.",
  addressHelp:
    "Como ghcr.io/ejemplo. Puede detenerse en una cuenta o una carpeta: no se aceptará nada más.",
  username: "Nombre de acceso",
  key: "Clave",
  keyHelp: "Basta con una clave que solo permita leer. Se cifra y no se volverá a mostrar nunca.",
  keyStays: "Déjela vacía para conservar la que está guardada.",
  test: "Probar",
  answers: "El registro responde.",
  accepts: "El registro responde y acepta la clave.",
  remove: "Retirar",
  removing: (name) => `¿Retirar «${name}»?`,
  removingHelp: "Ningún módulo podrá tomar más servicios de ahí.",
  removeThis: "Retirar el registro",
  inUse: "Hay servicios que vienen de este registro: no se puede retirar.",
  changes: "Lo que se ha hecho",
  added: "Autorizado",
  changed: (what) => `Modificado: ${what}`,
  removed: "Retirado",
  parts: { name: "nombre", address: "dirección", access: "acceso" },
  by: (name, when) => (name ? `por ${name}, ${when}` : when),
};

export default registries;
