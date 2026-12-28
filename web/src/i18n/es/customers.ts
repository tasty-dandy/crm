/** Customer accounts, and what they may use. */
import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const customers: Texts["customers"] = {
  title: "Cuentas de cliente",
  intro: "Dé a cada cuenta de cliente lo necesario para crear sus empresas.",
  none: "Aún no hay ninguna cuenta de cliente. Cada persona que se registra crea la suya.",
  createdBy: (name, email, when) => `Creada por ${name} (${email}). ${when}.`,
  without: "Sin recursos",
  allocate: "Asignar recursos",
  allocateThis: "Asignar",
  tenants: "Número de empresas",
  tenantsOf: (count, max) =>
    `${plural(count, "empresa", "empresas")}${max === null ? ", sin límite" : ` de ${max}`}`,
  unlimited: "Sin límite",
  spaceOf: (used, space) => `${used} de ${space}`,
  unknownUse: "Espacio ocupado desconocido",
  space: "Espacio para todas, en GB",
  server: "Servidor de las próximas empresas",
  left: (size) => `${size} por asignar`,
  noSpace: "Espacio por definir",
  over: (left) => `A este servidor solo le quedan ${left} por asignar. Puede continuar, pero podría llenarse.`,
  fewer: (count) =>
    `Esta cuenta de cliente ya tiene ${plural(count, "empresa", "empresas")}. No se eliminará ninguna, pero no podrá crear más.`,
  less: (used) => `Sus empresas ya ocupan ${used}. No se eliminará nada.`,
  moved: "Sus empresas actuales se quedan en su servidor. Solo las próximas irán a este.",
  allocated: (size) => `${size} asignados a cuentas de cliente`,
  inUse: "Este servidor está asignado a cuentas de cliente: no se puede quitar.",
  mine: {
    tenants: "Empresas",
    countOf: (count, max) =>
      max === null ? `${count}, sin límite` : `${count} de ${max}`,
    space: "Espacio",
    free: (size) => `${size} disponibles`,
    first: "Cree su primera empresa",
    full: (max) =>
      `Su cuenta de cliente ha alcanzado su límite: ${plural(max, "empresa", "empresas")}. Para crear otra, pídalo al administrador del CRM.`,
    yoursToGive: "Le corresponde a usted asignarle un servidor y espacio, ya que administra este CRM.",
    administrator: "Usted administra este CRM.",
    own: "Sus propias empresas",
    ownHelp: "Para crear empresas hace falta una cuenta de cliente. Usted también puede tener una.",
  },
};
export default customers;
