/** What an administrator exposes to the programs that make reports. */
import { number, plural } from "../words.ts";

export default {
  title: "Datos para los informes",
  subtitle: (tenant: string) =>
    `Lo que un programa como Excel o Power BI puede leer en ${tenant}.`,
  seenByAll: "Quien abre un informe ve todo lo que la clave leyó, sean cuales sean sus propios derechos aquí.",
  exposed: "Datos expuestos",
  count: (count: number, all: number) => `${plural(count, "objeto", "objetos")} de ${all}`,
  none: "Todavía no se expone nada.",
  noneHelp:
    "Marque los objetos que necesitan sus informes. Un programa los leerá después con una clave de API, sin poder modificar nunca nada aquí.",
  base: "Módulo básico",
  module: (name: string) => `Módulo ${name}`,
  /** Under the name of an object. */
  people: "Los responsables de las fichas.",
  with: (tables: string) => `Con: ${tables}.`,
  lists: (lists: string) => `Listas: ${lists}.`,
  columns: (count: number, all: number) => `${plural(count, "columna", "columnas")} de ${all}`,
  choose: "Columnas",
  columnsOf: (object: string) => `Columnas de «${object}»`,
  /** Beside a column. */
  personal: "RGPD",
  isNew: "Nuevo",
  always: "siempre",
  several: "varios valores",
  fresh: "Hay columnas nuevas que esperan su elección",
  freshHelp: "Contienen un dato personal: no salen mientras no las marque.",
  personalOut: (count: number) =>
    count === 1 ? "Sale 1 columna «RGPD»" : `Salen ${count} columnas «RGPD»`,
  personalComing: (count: number) =>
    count === 1 ? "Va a salir 1 columna «RGPD»" : `Van a salir ${count} columnas «RGPD»`,
  kept: "Su elección se guardará en el historial.",
  losing: "¿Dejar de exponer estos datos?",
  losingHelp:
    "Es posible que los informes que los usan dejen de actualizarse. Lo que ya se cargó en otro lugar se queda allí.",
  lose: "Dejar de exponerlos",
  cancelling: "¿Cancelar sus cambios?",
  forget: "Cancelar los cambios",
  /** In the history. */
  noColumn: "ninguna",
  readers: "Conexiones que leen estos datos",
  createKey: "Crear una clave de API",
  /** `right`: its name. */
  readersHelp: (right: string) =>
    `Una clave de API los lee si su perfil de acceso tiene el derecho «${right}». Dura un año como máximo.`,
  noReader: "Ninguna clave de API lee estos datos por ahora.",
  address: "Dirección para el programa",
  howTo: "Cómo conectar Excel o Power BI",
  steps: [
    "Cree un perfil de acceso con el derecho de leer los datos para los informes y el de ver los objetos deseados, y después una clave de API.",
    "En Excel: Datos, Obtener datos, Desde otras fuentes, Desde una fuente de OData. En Power BI: Obtener datos, Fuente de OData.",
    "Pegue la dirección de arriba.",
    "Elija la autenticación «Básica». Ponga cualquier nombre de usuario, y la clave como contraseña.",
    "Marque las tablas deseadas: sus vínculos ya se conocen.",
  ],
  keyOf: (owner: string) => `Clave de API de ${owner}`,
  readAt: (moment: string) => `Última lectura: ${moment}`,
  neverRead: "Nunca utilizada",
  until: (day: string) => `Hasta el ${day}`,
  endsIn: (days: number) =>
    days === 0 ? "Termina hoy" : `Termina en ${plural(days, "día", "días")}`,
  tooLong: "Rechazada: dura más de un año",
  /** When an access profile gets the right, and where a key is made. */
  longKeys: (count: number, names: string) =>
    count === 1
      ? `Esta clave dura más de un año: ${names}. Conserva su fin y sus demás derechos, pero no podrá leer los datos para los informes.`
      : `Estas claves duran más de un año: ${names}. Conservan su fin y sus demás derechos, pero no podrán leer los datos para los informes.`,
  aYear: "Este perfil de acceso lee los datos para los informes: la clave dura un año como máximo.",
  onlyYours: (objects: string) =>
    `Su rol no le muestra todas las fichas (${objects}): los informes hechos con esta clave solo tendrán las que usted ve.`,
  /** When someone is anonymised. */
  copies: "Pueden quedar copias en otros lugares.",
  copiesHelp: (count: number, names: string) =>
    count === 1
      ? `Esta conexión lee los contactos para informes: ${names}. Pida que se actualicen allí sus datos.`
      : `Estas conexiones leen los contactos para informes: ${names}. Pida que se actualicen allí sus datos.`,

  /** The same data, sent each night. */
  snowflake: {
    title: "Envío a Snowflake",
    intro: "Cada noche, el CRM puede enviar estos mismos datos a la cuenta de Snowflake de su empresa. Cada envío sustituye al anterior.",
    seenByAll: "Se envían todas las fichas, sin tener en cuenta los derechos de cada persona. Después, Snowflake decide quién las lee y factura el cálculo.",
    account: "Cuenta de Snowflake",
    accountHelp: "Por ejemplo «miorg-micuenta», o la dirección de su cuenta.",
    hour: "Cada noche a las",
    hourHelp: (timezone: string) => `Hora de ${timezone}.`,
    names: "Nombres usados en Snowflake",
    username: "Usuario",
    role: "Rol",
    warehouse: "Almacén de cálculo",
    database: "Base de datos",
    schema: "Esquema",
    toDo: "Falta abrir el acceso en Snowflake",
    toDoHelp: "Un administrador de Snowflake ejecuta este script una sola vez y luego usted prueba la conexión. No se envía nada antes.",
    script: "Script que ejecutar en Snowflake",
    scriptHelp: (role: string) =>
      `El CRM demuestra su identidad con una clave: no hay contraseña. Dé el rol ${role}_READER a quien deba leer los datos. La última línea vale para toda la cuenta: evita que los datos enviados se lean en el historial de consultas.`,
    ready: "El envío está activado.",
    waiting: (hour: string) => `El primer envío saldrá a las ${hour}.`,
    sent: (moment: string, tables: number, rows: number) =>
      `Último envío: ${moment}, ${plural(tables, "tabla", "tablas")}, ${plural(rows, "fila", "filas")}.`,
    sending: "Envío en curso…",
    failed: (moment: string) => `El envío del ${moment} no se completó.`,
    retry: "Los datos del último envío correcto siguen ahí. El CRM lo vuelve a intentar cada hora.",
    tried: "La conexión funciona.",
    stopping: "¿Detener el envío a Snowflake?",
    stoppingHelp: "El CRM olvida su clave y no envía nada más. Las tablas que ya están en Snowflake se quedan: elimínelas allí si es necesario.",
  },

  /** What an administrator prepares: some records of an object, and some columns. */
  prepared: {
    views: "Vistas preparadas",
    viewsHelp: "Una vista es una tabla más para sus informes: solo algunas fichas y algunas columnas. Sale aunque su objeto no esté marcado más arriba.",
    noView: "Todavía no hay ninguna vista.",
    newView: "Preparar una vista",
    viewOf: (object: string, columns: number, guard: string | null) =>
      `${object} · ${guard ?? "todas las fichas"} · ${plural(columns, "columna", "columnas")}`,
    broken: "Por corregir",
    brokenHelp: "Algo que esta vista necesita ya no está, o su guard depende de quién mira. Puede que ya no salga: corríjala.",
    viewIntro: "Una vista preparada: una tabla más para sus informes, solo con estas fichas y estas columnas.",
    gone: "Esta vista ya no existe",
    name: "1. Nombre",
    keyHelp: "El nombre técnico no cambia después.",
    keyKept: "El nombre técnico ya no cambia.",
    key: "Nombre técnico, en inglés",
    keyExample: "active_customers",
    records: "2. Qué fichas",
    recordsHelp: "Un objeto, y un guard para filtrar. Las fichas archivadas no salen.",
    object: "Objeto",
    guard: "Conservar solo (guard, opcional)",
    everything: "Todas las fichas",
    met: (met: number, total: number) => `${plural(met, "ficha", "fichas")} de ${number(total)}`,
    seeThem: "Verlas",
    hiddenObject: "Este objeto no se expone entero: solo saldrán estas fichas y estas columnas.",
    wholeObject: "Este objeto también se expone entero, con las columnas marcadas para él.",
    which: "3. Qué columnas",
    whichHelp: "Las del objeto, y las de un objeto vinculado cuando solo hay uno.",
    identifier: "Identificador",
    preview: "4. Vista previa",
    previewHelp: "Las primeras filas, tal como las leerá un informe.",
    noRow: "Ninguna ficha que mostrar.",
    chooseFirst: "Marque al menos una columna.",
    empty: "Vacío",
    yes: "Sí",
    no: "No",
    losingColumns: "¿Quitar estas columnas?",
    losingColumnsHelp: "Es posible que los informes que las usan dejen de actualizarse.",
    withdraw: "Quitar las columnas",
    deleting: (name: string) => `¿Eliminar la vista «${name}»?`,
    deletingHelp: "Los informes que la usan dejarán de actualizarse. No se elimina ninguna ficha.",
    askDeletion: "Eliminar la vista…",
  },
};
