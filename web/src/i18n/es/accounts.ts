import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const accounts: Texts["accounts"] = {
  statuses: { prospect: "Cliente potencial", customer: "Cliente", inactive: "Inactivo" },
  kind: {
    edit: "Modificar la cuenta",
    toEdit: "Para modificar las cuentas",
    archived: "Cuenta archivada.",
    nowArchived: "La cuenta está ahora archivada.",
    nowRestored: "La cuenta se ha restaurado.",
    unknown: "Cuenta no encontrada",
    unknownHelp: "Compruebe la dirección o busque la cuenta en la lista.",
  },
  /** Its page, for those who compose it. */
  page: {
    from: "Una cuenta",
    seenBy: "Los roles que tienen derecho a ver las cuentas.",
    createFirst: "Cree una cuenta para ver la ficha con datos reales.",
  },
  list: {
    search: "Buscar un nombre",
    create: "Nueva cuenta",
    archived: "Cuentas archivadas",
    noneArchived: "Ninguna cuenta archivada",
    seeArchived: "Ver las cuentas archivadas",
    seeAll: "Volver a las cuentas",
    welcome: "Su primer cliente le espera",
    welcomeHelp: "Añada una cuenta para empezar. Bastan unos pocos datos.",
    noMatch: "Ninguna cuenta coincide",
    noMatchHelp: "Pruebe con otro nombre o con menos filtros.",
    count: (count) => plural(count, "cuenta", "cuentas"),
  },
  allStatuses: "Todos los estados",
  allIndustries: "Todos los sectores",
  noIndustry: "Sin sector",

  create: "Crear la cuenta",
  toCreate: "Para crear una cuenta",
  askedForEach: (tenant) => `${tenant} lo pide para cada cuenta.`,
  restLater: "El resto se completa después, desde la ficha.",

  progress: "Progreso",
  bravo: "¡Enhorabuena!",
  nowCustomer: (name) => `${name} ya es su cliente.`,
  customerAgain: (name) => `${name} vuelve a ser su cliente.`,
  seeParent: "Ver la cuenta principal",
  hiddenParent: "Una cuenta que usted no ve",

  removeThisAddress: (line) => `Quitar la dirección ${line}`,
  noAddress: "Ninguna dirección",
  usedFor: "Se usa para",
  addressLine: "Dirección",
  addressMore: "Complemento",
  postalCode: "Código postal",
  city: "Ciudad",
  country: "País",
  countryAtFirst: (tenant) => `Al principio, el de ${tenant}.`,
  withoutCountry: "Sin país, no se comprueba nada.",
  /** Beside an address. */
  isPrimary: "Principal",
  primaryHelp: "Su ciudad aparece en la parte superior de la ficha.",
  replacesPrimary: (which: string) => `Ocupará el lugar de «${which}».`,
  /** After an address, in the history. */
  notPrimary: (which: string) => `${which} ya no es la dirección principal`,
  /** What a service says of an address. */
  checking: {
    check: "Validar la dirección",
    verified: "Dirección reconocida.",
    unknown: "Dirección no reconocida. Compruébela o guárdela tal cual.",
    noNumber: "La calle existe, pero no este número. Compruébelo o guárdela tal cual.",
    numberUnknown: "número desconocido",
    choose: "Elija la dirección correcta en la lista o guarde la suya tal cual.",
    saveAnyway: "Puede guardar la dirección tal cual.",
    source: (name: string) => `Fuente: ${name}`,
    unverified: "No verificada",
    checkIt: "Comprobar",
    checkThis: (line: string) => `Comprobar la dirección ${line}`,
  },
  saveAddress: "Guardar la dirección",
  removingAddress: "¿Quitar esta dirección?",
  addressAdded: "ha añadido una dirección",
  addressUpdated: "ha modificado una dirección",
  addressRemoved: "ha quitado una dirección",
  statusChanged: "ha cambiado el estado",

  industries: {
    noneYet: "Ningún sector por ahora. Un administrador los crea en «Módulos».",
    deleted: "Sector eliminado",
  },
};
export default accounts;
