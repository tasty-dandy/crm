import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const contacts: Texts["contacts"] = {
  kind: {
    edit: "Modificar el contacto",
    toEdit: "Para modificar los contactos",
    archived: "Contacto archivado.",
    nowArchived: "El contacto está ahora archivado.",
    nowRestored: "El contacto se ha restaurado.",
    unknown: "Contacto no encontrado",
    unknownHelp: "Compruebe la dirección o busque el contacto en la lista.",
  },
  /** Its page, for those who compose it. */
  page: {
    from: "Un contacto",
    seenBy: "Los roles que tienen derecho a ver los contactos.",
    createFirst: "Cree un contacto para ver la ficha con datos reales.",
  },
  list: {
    search: "Buscar un nombre, un correo, un número",
    create: "Nuevo contacto",
    archived: "Contactos archivados",
    noneArchived: "Ningún contacto archivado",
    seeArchived: "Ver los contactos archivados",
    seeAll: "Volver a los contactos",
    welcome: "Su primer contacto le espera",
    welcomeHelp: "Añada a una persona para empezar. Basta con su nombre.",
    noMatch: "Ningún contacto coincide",
    noMatchHelp: "Pruebe con otro nombre o con menos filtros.",
    count: (count) => plural(count, "contacto", "contactos"),
  },
  contact: "Contacto",
  noContact: "Ningún contacto",
  noAccount: "Ninguna cuenta",
  noJobTitle: "Sin cargo",
  ofAccount: (account) => <>Contactos de {account}</>,
  seeAll: "Ver todos los contactos",
  seeThese: (count) => `Ver los ${count} contactos`,

  create: "Crear el contacto",
  toCreate: "Para crear un contacto",
  roleAt: (account) => `Su función en ${account}.`,
  askedForEach: (tenant) => `${tenant} lo pide para cada contacto.`,

  addContact: "Añadir un contacto",
  addAccount: "Añadir una cuenta",
  account: "Cuenta",
  notKnownYet: "¿Esta persona aún no está en sus contactos?",
  createOne: "Crear un contacto",
  searchContact: "Buscar un contacto",
  searchAccount: "Buscar una cuenta",
  noAccountFound: "Ninguna cuenta coincide.",
  noContactFound: "Ningún contacto coincide.",
  chooseInList: "Elija de la lista.",
  someoneAt: (contact, account) => `${contact} en ${account}`,
  changeLink: "Modificar el vínculo",
  editLink: (name) => `Modificar el vínculo: ${name}`,
  removingLink: "¿Quitar este vínculo?",
  removingLinkHelp: (contact, account) =>
    `${contact} dejará de ser un contacto de ${account}. Se conservan ambas fichas.`,
  removeLink: "Quitar el vínculo",

  accountAdded: "ha añadido una cuenta",
  accountRemoved: "ha quitado una cuenta",
  jobTitleChanged: "ha cambiado el cargo",
  linkChanged: "ha modificado el vínculo con una cuenta",

  /** Nobody can tell who it was any more. */
  anonymising: {
    title: (name) => `¿Anonimizar a ${name}?`,
    gone: "Su nombre, sus correos, sus teléfonos y sus demás datos personales desaparecen de su ficha, del historial y de los mensajes recibidos.",
    shared: (count) =>
      count === 1
        ? "1 mensaje recibido habla también de otra persona."
        : `${count} mensajes recibidos hablan también de otras personas.`,
    /** About the data of the others there. */
    sharedHelp: (count) =>
      count === 1
        ? "Sus datos también se vaciarán en él."
        : "Sus datos también se vaciarán en ellos.",
    see: "Verlo",
    final: "Es definitivo.",
    finalHelp: "Nadie podrá volver atrás.",
    inactive: "Desactivada",
    by: (when, person) => (person ? `Anonimizada el ${when} por ${person}.` : `Anonimizada el ${when}.`),
    closed: "Esta ficha ya no se puede modificar.",
    told: "ha anonimizado a la persona",
  },
  retention: {
    title: "Datos personales",
    copy: "En un entorno de prueba, los contactos ya están enmascarados. El plazo se configura en producción.",
    without: "Personas sin actividad",
    after: "Anonimizar un contacto después de",
    years: (years) => (years === 1 ? "1 año sin actividad" : `${years} años sin actividad`),
    help: "De 1 a 10 años. Las cuentas no se ven afectadas.",
    activity: "Lo que cuenta como actividad:",
    activities: [
      "su ficha se crea o se modifica;",
      "una cita, una oportunidad u otro elemento se vincula a su ficha;",
      "un mensaje recibido de otro programa habla de la persona.",
    ],
    reading: "Consultar la ficha no cuenta.",
    shorter: (years, count) => {
      const after = years === 1 ? "1 año" : `${years} años`;
      return count === 1
        ? `Con ${after}, 1 contacto se anonimizará en 30 días.`
        : `Con ${after}, ${count} contactos se anonimizarán en 30 días.`;
    },
    shorterHelp: (count) =>
      count === 1
        ? "Es definitivo. Hasta entonces, todavía puede conservarlo."
        : "Es definitivo. Hasta entonces, todavía puede conservarlos.",
    see: (count) => (count === 1 ? "Ver el contacto" : `Ver los ${count} contactos`),
    change: (years) => (years === 1 ? "Pasar a 1 año" : `Pasar a ${years} años`),
    added: (years) =>
      years === 1 ? "Anonimizados al pasar a 1 año" : `Anonimizados al pasar a ${years} años`,
    soon: "Próximas anonimizaciones",
    nobody: "Nadie. Un contacto aparece aquí 30 días antes.",
    told: (count) =>
      count === 1
        ? "1 contacto. Si no se hace nada, se anonimizará en la fecha indicada."
        : `${count} contactos. Si no se hace nada, se anonimizarán en la fecha indicada.`,
    noAccount: "Sin cuenta.",
    dates: (last, due) => `Última actividad el ${last}. Anonimización el ${due}.`,
    kept: "ha conservado el contacto más tiempo",
  },

  reach: "Datos de contacto",
  noReach: "Ningún correo ni teléfono",
  emails: {
    label: "Correo electrónico",
    add: "Añadir un correo",
    edit: "Modificar el correo",
    removing: "¿Quitar este correo?",
    added: "ha añadido un correo",
    updated: "ha modificado un correo",
    removed: "ha quitado un correo",
  },
  phones: {
    label: "Teléfono",
    add: "Añadir un teléfono",
    edit: "Modificar el teléfono",
    removing: "¿Quitar este teléfono?",
    added: "ha añadido un teléfono",
    updated: "ha modificado un teléfono",
    removed: "ha quitado un teléfono",
  },
};
export default contacts;
