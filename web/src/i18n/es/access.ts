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
  connections: "Mis conexiones",
  newKey: "Nueva clave de API",
  noConnection: "Ninguna conexión",
  noConnectionHelp: "Una clave de API permite que una aplicación trabaje en su lugar, con uno de sus perfiles de acceso. Un agente, como Claude, se conecta sin clave.",
  /** Before the link to the contract of the API. */
  forDevelopers: "¿Una aplicación escrita por usted o por un proveedor?",
  documentation: "Documentación de la API",
  kinds: { key: "Clave de API", agent: "Agente" },
  kind: "Tipo",
  profile: "Perfil de acceso",
  end: "Fin",
  endless: "Sin fin",
  lastCall: "Última llamada",
  never: "nunca",
  state: "Estado",
  states: { active: "Activa", suspended: "Suspendida", ended: "Finalizada", cut: "Cortada" },
  suspended: "Su rol ya no le permite crear una clave de API. Sus claves están suspendidas, y volverán a funcionar si se le devuelve este permiso.",
  usedBy: (names) =>
    `Utilizado por: ${names}.`,
  notUsed: "Utilizado por: ninguna conexión.",
  inUse: (count, names) =>
    count === 1
      ? `Una conexión utiliza este perfil: ${names}. El cambio se aplica a su próxima llamada.`
      : `${count} conexiones utilizan este perfil: ${names}. El cambio se aplica a su próxima llamada.`,
  successor: (count) =>
    count === 1 ? "Una conexión lo utiliza. ¿Qué perfil lo sustituye?" : `${count} conexiones lo utilizan. ¿Qué perfil lo sustituye?`,
  profileFirst: "Empiece por un perfil de acceso",
  profileFirstHelp: "Indica lo que podrá hacer la clave. Después volverá a la clave.",
  keyExample: "Ejemplo: Sitio web",
  keyName: "El nombre de la aplicación que la utiliza. Aparece en el historial de las fichas.",
  ends: { days: "En 90 días", year: "En 1 año", date: "En una fecha", never: "Sin fin" },
  lastDay: "Último día",
  until: (day) =>
    `Funcionará hasta el ${day} incluido.`,
  endlessHelp: "Funcionará hasta que usted la corte.",
  createKey: "Crear la clave",
  ready: "Su clave está lista",
  copyNow: "Cópiela ahora: no se volverá a mostrar nunca.",
  key: "Clave de API",
  copiedKey: "He copiado la clave",
  leavingKey: "Esta clave no se volverá a mostrar nunca. Si no la ha copiado, tendrá que crear otra.",
  stay: "Quedarse",
  askCut: "Cortar…",
  cutOne: (name) =>
    `Cortar «${name}»`,
  cutTitle: (name) =>
    `¿Cortar «${name}»?`,
  cutHelp: "Sus llamadas se rechazarán de inmediato. Una conexión cortada no se restablece: habrá que crear una nueva clave.",
  cut: "Cortar la conexión",
};

export default access;
