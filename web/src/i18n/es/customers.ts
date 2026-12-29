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
  copies: {
    title: "Copias",
    help: "Una copia sirve para probar ajustes sin tocar la producción.",
    allowed: "Permitir copias",
    count: "Número de copias",
    space: "Espacio para todas las copias, en GB",
    servers: "Servidores donde pueden ir las copias",
    of: (count: number, max: number | null) =>
      `${plural(count, "copia", "copias")}${max === null ? ", sin límite" : ` de ${max}`}`,
    over: (server: string, left: string) =>
      `A ${server} solo le quedan ${left} para asignar a las copias. Puede continuar, pero podría llenarse.`,
    fewer: (count: number) =>
      `Esta cuenta de cliente ya tiene ${plural(count, "copia", "copias")}. No se eliminará ninguna, pero no podrá crear más.`,
    less: (used: string) => `Sus copias ya ocupan ${used}. No se eliminará nada.`,
    levels: { soon_full: "Copias casi llenas", full: "Copias llenas", blocked: "Entrada bloqueada en las copias" },
  },
  allocated: (size) => `${size} asignados a cuentas de cliente`,
  inUse: "Este servidor está asignado a cuentas de cliente: no se puede quitar.",
  levels: { soon_full: "Casi lleno", full: "Espacio lleno", blocked: "Registro bloqueado" },
  addSpace: "Añadir espacio",
  addSpaceTo: (name) => `Añadir espacio a ${name}`,
  warnings: {
    soon_full: "El espacio está casi lleno.",
    full: "El espacio está lleno.",
    blocked: "El registro de datos está bloqueado.",
    soonHelp: "Pida más espacio antes de alcanzar el límite.",
    fullHelp: (limit) =>
      `A partir de ${limit}, nadie podrá guardar nada. Ya no puede crear empresas.`,
    blockedHelp:
      "Sus equipos pueden consultar y eliminar, pero no guardar nada, hasta que un administrador del CRM añada espacio.",
    blockedForMembers:
      "El espacio de su empresa está lleno. Puede consultar y eliminar, pero no añadir ni modificar nada. Avise al administrador de su empresa.",
  },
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
    noAccess: "No tiene acceso",
    notOpen: "Su creación no ha terminado",
    letIn: "Darme acceso",
    letInLabel: (tenant) => `Darme acceso a ${tenant}`,
    elsewhere: "En otras cuentas de cliente",
  },
  change: (name) => `${name}, cambiar de cuenta de cliente`,
  admins: {
    title: "Administradores",
    intro: (customer) => `Crean las empresas de ${customer} y siguen su espacio.`,
    alone: "Nadie más administra esta cuenta de cliente. Invite a una segunda persona, para que siga gestionada en caso de ausencia o de salida.",
    removeLabel: (name) => `Quitar a ${name}`,
    removeTitle: (name) => `¿Quitar a ${name}?`,
    removeHelp: (name, customer) =>
      `${name} ya no podrá crear empresas para ${customer} ni invitar a administradores.`,
    accessKept: "Sus accesos a las empresas no cambian.",
    join: (customer) => `Administrar ${customer}`,
    invitedBy: (name) =>
      `${name} le invita a administrar esta cuenta de cliente: crear sus empresas y seguir su espacio.`,
    accept: "Aceptar la invitación",
  },
};
export default customers;
