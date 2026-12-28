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
    `${plural(count, "empresa", "empresas")} de ${max}`,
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
};
export default customers;
