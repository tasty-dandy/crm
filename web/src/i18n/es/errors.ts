import type { Labels } from "../../api/types/Labels.ts";
import type { ModuleUse } from "../../api/types/ModuleUse.ts";
import type { PatternProblem } from "../../api/types/PatternProblem.ts";
import type { Usage } from "../../api/types/Usage.ts";
import { TABLES } from "../../api/types/catalogue.ts";
import { calendarDate, fileSize, list, sinceDay } from "../../ui/format.ts";
import { named, tableName, titleText, ownName } from "../names.ts";
import formats from "./formats.ts";
import forms from "./forms.ts";
import formulas from "./formulas.ts";
import legal from "./legal.ts";
import links from "./links.ts";
import objects from "./objects.ts";
import workflows from "./workflows.ts";
import { actionFailed, capital, enumeration, type FailureTexts, number, offFormat, type PermissionTexts, plural, type ReasonTexts, sentence } from "../words.ts";

export const failures: FailureTexts = {
  unreachable: "El servidor no responde. Compruebe su conexión y vuelva a intentarlo.",
  unreadable: "El servidor no responde correctamente. Vuelva a intentarlo en un momento.",
  internal: "El servidor ha tenido un problema. Vuelva a intentarlo en un momento.",
  unavailable: "Esta empresa no está disponible por ahora. Vuelva a intentarlo en un momento.",
  unfinished: "No se ha completado el inicio de sesión. Vuelva a empezar.",
  unauthorized: "Su sesión ha terminado. Inicie sesión de nuevo.",
  forbidden: "No tiene permiso para hacer esto.",
  too_many_attempts: "Demasiados intentos. Espere unos minutos y vuelva a intentarlo.",
  too_many_calls: "Demasiadas llamadas en un minuto. Espere un momento y vuelva a intentarlo.",
  too_slow: "La respuesta tarda demasiado en prepararse. Pida menos a la vez, o vuelva a intentarlo en un momento.",
  identity_provider: "El servicio de conexión no ha respondido como se esperaba. Reinténtelo.",
  not_found: "No encontrado. Puede que este elemento se haya eliminado.",
  invalid: "Este valor no se acepta.",
  conflict: "Ha habido un cambio mientras tanto. Recargue la página.",
  bad_request: "No se ha entendido la petición. Recargue la página y vuelva a empezar.",
};

export const permissions: PermissionTexts = {
  "schemas.write": "personalizar las propiedades de las fichas",
  "schemas.create_modules": "crear módulos",
  "guards.write": "crear y modificar los guards",
  "feed.read": "leer los datos para los informes",
  "views.export": "exportar a una hoja de cálculo",
  "imports.run": "importar un archivo Excel o CSV",
  "relations.write": "añadir y modificar los tipos de relación",
  "workflows.force": "forzar una etapa de un workflow",
  "presets.write": "crear y modificar los presets",
  "accounts.read": "ver las cuentas",
  "accounts.write": "modificar las cuentas",
  "accounts.archive": "archivar las cuentas",
  "accounts.merge": "fusionar las cuentas",
  "contacts.read": "ver los contactos",
  "contacts.write": "modificar los contactos",
  "contacts.archive": "archivar los contactos",
  "contacts.merge": "fusionar los contactos",
  "api.connect_agent": "conectar un agente",
  "api.create_key": "crear una clave de API",
  "api.manage_connections": "gestionar las conexiones API",
  "reports.create": "crear informes",
  admin: "administrar la empresa",
  member: "ser miembro de la empresa",
  manage_site: "administrar el CRM",
};

/** What else comes with some of them. */
export const permissionHelp: Partial<PermissionTexts> = {
  "schemas.create_modules":
    "También puede guardar una versión en un entorno de prueba. Aplicar en producción sigue siendo cosa del administrador.",
  "feed.read":
    "Puede dar a un programa como Excel una clave que lee lo que un administrador eligió exponer, entre las fichas que él mismo ve.",
  "views.export":
    "Puede llevarse en un archivo Excel lo que le muestran las listas y las tablas. Un archivo ya no sigue ningún derecho.",
  "imports.run":
    "Configura importaciones y las vuelve a lanzar, sin superar sus demás derechos: solo rellena los objetos que puede modificar.",
  "relations.write":
    "También en producción, de inmediato y sin versión. Relacionar dos fichas solo requiere el permiso de modificar la ficha.",
  "workflows.force":
    "Hace pasar una ficha a la etapa siguiente sin que se cumpla la condición, indicando un motivo. Si el botón está reservado a ciertos roles, necesita uno de ellos.",
  "api.connect_agent":
    "Puede dejar que un agente, como Claude, trabaje en su lugar, sin superar sus propios permisos.",
  "api.create_key":
    "Puede dar a otro programa una clave que trabaja en su lugar, sin superar sus propios permisos. Una clave se copia y se transmite.",
  "api.manage_connections":
    "Puede ver las conexiones API de toda la empresa, y cortarlas.",
  "reports.create":
    "Crea sus informes en Superset. Allí solo ve las fichas y los campos que ve en el CRM.",
};

const patternProblems: Record<PatternProblem, string> = {
  class_unclosed: "un corchete «[» no está cerrado.",
  group_unclosed: "un paréntesis «(» no está cerrado.",
  group_unopened: "un paréntesis «)» no está abierto.",
  repetition: "una repetición entre llaves «{ }» no es correcta.",
  nothing_to_repeat: "«*», «+», «?» o «{» no sigue a nada que repetir.",
  range: "entre corchetes, un intervalo está al revés, como «9-0».",
  escape: "una barra «\\» va seguida de un signo desconocido.",
  unsupported: "usa una escritura que el CRM no acepta, como «(?=» o «\\1».",
  other: "el CRM no la entiende.",
};

const day = (date: string) => (date === "today" ? "hoy" : `el ${calendarDate(date)}`);
const ofDay = (date: string) => (date === "today" ? "de hoy" : `del ${calendarDate(date)}`);

/** What leads from a module to another one. */
function thing(use: ModuleUse): string {
  if ("field" in use) return `el campo «${named(use.field)}»`;
  if ("table" in use) return `la tabla «${named(use.table)}»`;
  if ("page" in use) return `la página «${named(use.page)}»`;
  if ("guard" in use) return `el guard «${named(use.guard)}»`;
  if ("screen" in use) return `la pantalla «${named(use.screen)}»`;
  if ("form" in use) return `la forma «${named(use.form)}»`;
  if ("fill" in use) return `el relleno de «${named(use.fill)}»`;
  if ("workflow" in use) return `el workflow «${named(use.workflow)}»`;
  if ("automation" in use) return `el automatismo «${named(use.automation)}»`;
  if ("transaction" in use) return `la transacción «${named(use.transaction)}»`;
  if ("public_form" in use) return `el formulario público «${named(use.public_form)}»`;
  if ("date_rule" in use) return `la fecha «${named(use.date_rule)}» de un evento`;
  if ("duplicate_rule" in use) return `la regla de duplicados «${named(use.duplicate_rule)}»`;
  if ("service" in use) return `el servicio «${named(use.service)}»`;
  return `el widget «${named(use.widget)}»`;
}

const uses = (all: Usage[]) => enumeration(all.map(({ labels }) => `«${named(labels)}»`));
const things = (uses: ModuleUse[]) => enumeration(uses.map(thing));
const quotedAll = (all: Labels[]) => enumeration(all.map((one) => `«${named(one)}»`));

/** Without a name, that of the program. */
const owner = (by: Labels | null) => (by ? `el módulo «${named(by)}»` : "el módulo de base");

export const reasons: ReasonTexts = {
  required: "Hay que rellenarlo.",
  too_long: ({ max }) => `${number(max)} caracteres como máximo.`,
  forbidden_character: "Contiene un carácter no permitido.",
  invalid_email: "Esta dirección de correo no es válida.",
  out_of_range: ({ min, max }) => `Entre ${number(min)} y ${number(max)}.`,
  record_changed: "Otra persona ha modificado esta ficha mientras tanto.",
  list_changed: "La lista ha cambiado mientras tanto. Vuelva a empezar.",
  message_not_in_error: "Este mensaje ya no está en error: se acaba de volver a procesar o de abandonar.",
  message_replaying: "Este mensaje se está reprocesando.",
  message_anonymised: "Este mensaje se ha anonimizado: ya no se puede volver a procesar.",
  message_erased: "Este mensaje se ha borrado: ya no se puede volver a procesar.",
  chain_too_long: ({ max }) =>
    `Demasiadas reacciones en cadena: ${number(max)} como máximo. Compruebe que los workflows no se vuelvan a iniciar entre sí.`,
  missing_permission: ({ permission }) =>
    // Those about the objects of a company have no name here.
    permission in permissions
      ? `Le falta este permiso: ${permissions[permission as keyof PermissionTexts]}.`
      : failures.forbidden,
  invalid_tenant: "Esta empresa no existe.",
  missing_tenant: "Hay que indicar de qué empresa se trata.",
  other_tenant_token: "Este acceso es para otra empresa.",
  no_access: "Su acceso no abre esta empresa.",
  single_tenant_session: "Su acceso solo abre una empresa.",
  last_administrator: "Debe quedar al menos un administrador.",
  unknown_role: "Este rol no existe.",
  unknown_profile: "Este perfil no existe.",
  unknown_team: "Este equipo no existe.",
  team_named: "Hay fichas con este equipo: indique cuál lo sustituye, o ninguno.",
  not_in_team: "Esta persona no está en el equipo de este campo.",
  several_ticked: ({ count }) =>
    `${plural(count, "ficha tiene", "fichas tienen")} varias líneas marcadas: confirme que solo sigue marcada la más reciente.`,
  always_one: "Una línea debe tenerlo siempre: marque otra.",
  replacement_needed: "Indique qué línea la sustituye.",
  unknown_replacement: "Esta línea no puede sustituirla.",
  opens_records: ({ count }) =>
    `${count} ${Number(count) === 1 ? "ficha se abre" : "fichas se abren"} a las personas designadas: confírmelo.`,
  unknown_member: "Esta persona no es miembro de la empresa.",
  absence_over: "Este día ya ha pasado.",
  owner_out_of_sight:
    "Ya no vería esta ficha. Elíjase a usted, o a alguien cuyas fichas vea.",
  unknown_permission: ({ name }) => `El permiso «${name}» no existe.`,
  role_name_taken: "Ya hay un rol con este nombre.",
  profile_name_taken: "Ya hay un perfil con este nombre.",
  team_name_taken: "Ya hay un equipo con este nombre.",
  access_profile_name_taken: "Uno de sus perfiles de acceso ya tiene este nombre.",
  nothing_allowed: "Marque al menos un permiso: sin ninguno, este perfil de acceso no permitiría nada.",
  accesses_for_people: "Una aplicación no tiene acceso a las conexiones ni a los perfiles de acceso: solo la persona los gestiona.",
  last_access_profile: "Es su último perfil de acceso, y hay conexiones que lo utilizan. Cree otro, o córtelas primero.",
  unknown_access_profile: "Este perfil de acceso ya no existe. Elija otro.",
  last_day_over: "Elija hoy o un día futuro.",
  reports_for_a_year: ({ latest }) => `Una clave que lee los datos para los informes dura un año como máximo: elija un fin no posterior al ${calendarDate(latest)}.`,
  reports_need_key: "Estos datos solo se leen con una clave de API.",
  unknown_exposed_object: "Este objeto no existe o no se puede exponer.",
  unknown_exposed_column: ({ name }) => `La columna «${name}» ya no existe. Vuelva a cargar la página.`,
  view_key_format: "Use letras minúsculas sin acentos, cifras y «_», empezando por una letra.",
  view_key_taken: ({ key }) => `El nombre técnico «${key}» ya lo usa un objeto u otra vista.`,
  report_view_exists: ({ name }) => `Otra vista ya se llama «${name}».`,
  view_guard_about_me:
    "Este guard contiene «soy yo»: lo que sale cambiaría según el propietario de la clave. Elija otro.",
  report_tool_stopped:
    "Superset no responde. El resto del CRM funciona: inténtelo de nuevo en unos minutos.",
  no_report_readers:
    "El servidor de esta base no permite que el CRM cree las cuentas de lectura de los informes. Pregunte al administrador del CRM.",
  snowflake_account_format: "Indique el nombre de la cuenta, por ejemplo «miorg-micuenta», o su dirección en snowflakecomputing.com.",
  snowflake_name_format: "Use letras sin acentos, cifras y «_», empezando por una letra.",
  snowflake_not_linked: "No hay ninguna cuenta de Snowflake vinculada.",
  snowflake_not_tried: "Pruebe primero la conexión.",
  snowflake_silent: "Snowflake no responde. Compruebe el nombre de la cuenta.",
  snowflake_closed: ({ message }) => "Snowflake niega el acceso al CRM. Compruebe que se ejecutó el script." + (message && ` (${message})`),
  snowflake_refuses: ({ code, message }) => `Snowflake rechazó la solicitud: ${message} (${code})`,
  snowflake_unread: "El CRM no pudo preparar los datos.",
  view_guard_missing: ({ name }) => `La vista «${named(name)}» usa un guard que no está.`,
  invalid_agent_request: "Esta solicitud no es válida. No se ha autorizado nada. Vuelva a empezar desde la aplicación.",
  key_in_address: "Una clave nunca se escribe en una dirección: envíela en la cabecera Authorization. Corte esta, y cree otra.",
  for_screens: () => "Esta dirección está reservada a las pantallas del CRM. Una aplicación llama a las que empiezan por /api/v1.",
  already_member: "Esta persona ya tiene acceso a la empresa.",
  already_administrator: "Esta persona ya administra esta cuenta de cliente.",
  already_invited: "Ya hay una invitación pendiente para esta persona. Anúlela para crear otra.",
  slug_taken: ({ free }) => `Esta dirección ya está en uso.${free ? ` Pruebe por ejemplo ${free}.` : ""}`,
  slug_reserved: "Esta dirección está reservada.",
  slug_format: "De 2 a 40 caracteres: minúsculas sin acentos, cifras y guiones.",
  culture_required: "Deje al menos un idioma.",
  closed_culture: "Este idioma no está disponible en la empresa.",
  level_out_of_range: ({ least, most }) => `Elija un nivel de ${least} a ${most}.`,
  levels_reversed: "La celda más pequeña no puede ser más grande que la más grande.",
  not_geojson: ({ line }) => line > 0 ? `Este archivo no es un GeoJSON legible: se detiene en la línea ${number(line)}.` : "Este archivo no es GeoJSON.",
  no_contour: "Este archivo no tiene ningún contorno: solo puntos o líneas, o nada.",
  other_coordinates: ({ system }) => `Este archivo no está en latitud y longitud${system ? ` (indica ${system})` : ""}. Expórtelo en WGS 84 (EPSG:4326).`,
  no_space_for_zones: "No queda espacio suficiente para este archivo.",
  property_missing: ({ name }) => `El archivo no tiene la propiedad «${name}».`,
  identifier_missing: "Indique qué propiedad es el identificador de las zonas.",
  role_taken: "Solo una propiedad puede ser el identificador y solo una el nombre.",
  property_name_taken: "Otra propiedad ya tiene este nombre.",
  zone_set_name_taken: "Otro conjunto ya tiene este nombre.",
  zones_not_ready: "Las celdas de este archivo aún se están calculando.",
  no_zone_ready: "Ninguna zona está lista para guardarse.",
  zone_file_changed: "Este archivo ya se ha guardado o reemplazado.",
  unknown_country: "País desconocido.",
  unknown_currency: "Moneda desconocida.",
  currency_not_accepted: "La empresa no acepta esta moneda.",
  reference_currency: "Es la moneda de referencia. Elija antes otra como referencia.",
  already_installed: "El CRM ya está instalado. Inicie sesión.",
  password_length: ({ min, max }) => `De ${number(min)} a ${number(max)} caracteres.`,
  wrong_credentials: "Correo o contraseña incorrectos.",
  code_expected: "Introduzca también su código.",
  wrong_code: "Este código no es correcto. Cambia cada 30 segundos: use el último.",
  code_key_expired: "Esta imagen ha caducado. Vuelva a empezar para obtener otra.",
  code_required: "Esta empresa exige un código además de la contraseña.",
  provider_required: ({ provider }) => `En esta empresa solo se entra con ${provider}.`,
  own_entrance_first: "Primero entre una vez con este servicio y active su código: si no, podría quedarse fuera.",
  provider_imposed: "En esta empresa solo se entra con este servicio. Permita primero entrar de otra forma.",
  unknown_person: "Nadie tiene este correo.",
  no_code: "Esta persona no tiene código.",
  invalid_challenge: "No se ha completado el inicio de sesión. Vuelva a empezar.",
  invalid_invitation: "Esta invitación ya no es válida.",
  invalid_password_link: "Este enlace ya no sirve. Duraba 1 hora y solo servía una vez.",
  invalid_address: "Se espera una dirección completa, que empiece por https://, sin contraseña ni parámetros.",
  no_general_address: "El CRM no conoce su propia dirección: no puede enviar un enlace.",
  no_mailer: "El CRM no envía correos por el momento.",
  storage_taken: "Otro CRM ya guarda aquí sus copias de seguridad. Elija un bucket reservado a este.",
  invalid_color: "Se espera un color, como #1b7a43.",
  not_a_picture: "Se espera una imagen PNG o JPEG.",
  file_too_large: ({ max }) => `Archivo demasiado pesado: ${fileSize(max)} como máximo.`,
  file_kind_refused: "Este tipo de archivo no se acepta. Un programa, un script o una página web siempre se rechaza.",
  not_that_kind: ({ extension }) => `Este archivo no es un ${extension.toUpperCase()}.`,
  file_with_macros: "Este documento contiene macros, que son pequeños programas. Guárdelo sin ellas.",
  empty_file: "Este archivo está vacío.",
  images_only: "Este campo solo acepta imágenes.",
  documents_only: "Este campo solo acepta documentos, no imágenes.",
  file_gone: "Este archivo ya no existe.",
  files_unavailable: "No se puede acceder a los archivos por el momento. Avise a su administrador.",
  disk_full: "No queda espacio. Avise a su administrador.",
  already_joined: "Ya tiene acceso a esta empresa. Inicie sesión.",
  account_exists: "Alguien ya usa este correo. Introduzca su contraseña.",
  no_password: "Este correo inicia sesión sin contraseña. Pida una al soporte del CRM y vuelva a abrir este enlace.",
  not_installed: "El CRM aún no está instalado. Su administrador debe crear antes su acceso.",
  terms_not_accepted: "Acepte las condiciones generales de uso para crear su cuenta.",
  terms_outdated: "Las condiciones acaban de cambiar. Lea la nueva versión y acéptela.",
  terms_to_accept: "Acepte las condiciones de uso para continuar.",
  legal_information_missing: ({ fields }) =>
    `Falta en este texto: ${list(fields.map((field) => legal.fields[field]))}.`,
  legal_text_changed: "Alguien acaba de modificar este texto. Recargue la página para ver su versión.",
  email_taken: "Ya existe un acceso con este correo. Inicie sesión.",
  customer_exists: "Ya tiene una cuenta de cliente.",
  no_resources: "Su cuenta de cliente aún no tiene recursos. El administrador del CRM debe asignárselos.",
  tenant_limit_reached: ({ max }) => `Su cuenta de cliente ha alcanzado su límite: ${plural(max, "empresa", "empresas")}.`,
  space_full: "A su cuenta de cliente no le queda espacio para otra empresa. Pídalo al administrador del CRM.",
  entry_blocked: "El registro de datos está bloqueado: el espacio de la empresa está lleno. Todavía puede consultar y eliminar.",
  providers_disabled: "La conexión con otro servicio no está activada en este CRM.",
  unknown_provider: "Este servicio de conexión no existe o ya no está activo.",
  provider_name_taken: "Ya hay un servicio de conexión con este nombre.",
  no_provider_there: "Ningún servicio de conexión responde en esta dirección.",
  identity_taken: "Esta identidad ya está vinculada a otra persona.",
  email_domain_format: ({ name }) => `«${name}» no es un dominio de correo. Ejemplo: norelia.fr`,
  email_domain_taken: ({ name, provider }) => `Los correos de ${name} ya van a ${provider}.`,
  secret_refused:
    "El servicio de conexión rechaza este secreto. Quizá haya caducado o esté mal copiado. En Microsoft, hace falta su «Valor», no su «Id.».",
  provider_not_tested: "Pruebe primero esta conexión.",
  only_entrance:
    "Ningún administrador podría entrar. Antes, un administrador debe tener una contraseña u otro servicio.",
  other_tenant_invitation: "Esta invitación es para otra empresa.",
  invited_email_expected: "Inicie sesión con la dirección de correo invitada.",
  sign_in_expired: "Este inicio de sesión ha caducado. Vuelva a empezar.",
  host_format: "Se espera un nombre de dominio, como yoops.org.",
  site_name_format: ({ name }) =>
    `«${name}» no es posible: minúsculas sin acentos, cifras y guiones.`,
  too_many_names: ({ max }) => `${number(max)} nombres como máximo.`,
  site_name_used: ({ name, tenant }) => `«${name}» ya es la dirección de ${tenant}.`,
  no_secret_key:
    "El CRM no puede guardar contraseñas: se inició sin clave de cifrado (CRM_SECRET_KEY).",
  registry_name_taken: "Un registro ya tiene ese nombre.",
  registry_exists: ({ name }) => `Esta dirección ya está autorizada con el nombre «${name}».`,
  registry_address_format: "Se espera la dirección de un registro, como ghcr.io/ejemplo.",
  registry_not_https: "La dirección debe ser https: lo que viene de ahí debe estar protegido.",
  registry_not_there: "No hay ningún registro en esta dirección.",
  registry_silent: "El registro no responde.",
  registry_not_public:
    "Esta dirección lleva a una red interna. Solo un ajuste del servidor puede autorizarla (CRM_REGISTRY_ALLOW_PRIVATE_NETWORK).",
  registry_key_refused: "El registro rechaza la clave.",
  registry_refuses: ({ status }) => `El registro rechaza la petición (código ${status}).`,
  registry_unreadable: "El registro envía una respuesta incompleta o que el CRM no sabe leer.",
  registry_in_use: ({ count }) =>
    `${plural(count, "servicio viene", "servicios vienen")} de este registro: no se puede cambiar nada.`,
  registry_uses_unknown: ({ count }) =>
    `${plural(count, "empresa no responde", "empresas no responden")}: no se puede saber si usan este registro. Inténtelo más tarde.`,
  registry_gone: "Este registro ya no está autorizado.",
  package_format: "Se espera el nombre de un paquete: minúsculas, cifras, guiones y /.",
  package_outside: ({ address }) => `Este paquete no está en lo que está autorizado (${address}).`,
  package_missing: "Este paquete o esta versión no existe en el registro.",
  package_private: "El registro no deja leer este paquete: no existe, o pide una clave.",
  package_not_service: "Este paquete no contiene un servicio del CRM.",
  package_too_big: ({ max }) => `Este archivo es demasiado grande: ${number(max)} MB como máximo.`,
  version_format: "Se espera un número de versión, como 1.4.0.",
  server_name_taken: "Ya hay una conexión con este nombre.",
  server_exists: ({ name }) =>
    `Este servidor ya está conectado con el nombre «${name}».`,
  server_host_format:
    "Se espera solo una dirección, como db.ejemplo.es, sin https:// ni puerto.",
  server_unreachable: "Ningún servidor PostgreSQL responde en esta dirección y este puerto.",
  server_unencrypted: "Este servidor no acepta conexiones cifradas. Active SSL en PostgreSQL.",
  server_refuses:
    "El servidor rechaza la entrada. Compruebe el usuario, la contraseña y que el servidor acepte las conexiones del CRM.",
  server_fails: ({ code }) =>
    `El servidor respondió con un error (código PostgreSQL ${code}).`,
  server_cannot_create: "Este usuario no tiene derecho a crear bases (CREATEDB).",
  server_too_old: ({ found, min }) =>
    `Este servidor tiene PostgreSQL ${found}. Se necesita la versión ${min} o una posterior.`,
  server_in_use: ({ count }) =>
    `Este servidor aún contiene ${plural(count, "base", "bases")}. No se puede quitar.`,
  server_allocated: ({ count }) =>
    `Este servidor está asignado a ${plural(count, "cuenta de cliente", "cuentas de cliente")}. No se puede quitar.`,
  server_gone: "Este servidor acaba de quitarse. Elija otro.",
  server_lacks_databases: ({ count }) =>
    `En esta dirección faltan: ${plural(count, "base de empresa", "bases de empresas")}.`,
  main_server: "Es el servidor del propio CRM: su conexión no se cambia aquí.",

  repository_address: "Se espera una dirección que empiece por https://, sin contraseña dentro.",
  repository_unreachable: "Nada responde en la dirección del repositorio git.",
  repository_not_found: "No hay ningún repositorio git en esta dirección, o la clave no permite verlo.",
  repository_key_refused: "La clave de acceso es rechazada. Quizá haya caducado o esté mal copiada.",
  repository_read_only: "La clave permite leer, pero no escribir. En su servicio git, dele permiso para escribir en este repositorio.",
  repository_used: "Este repositorio ya contiene versiones de ajustes. Use otro, vacío.",
  repository_branch: "Este nombre de rama no es posible. Use letras sin acentos, cifras, guiones o puntos.",
  repository_branch_used: "Esta rama ya contiene otra cosa o es la de una copia. Elija otro nombre.",
  repository_changed: "El repositorio git ha cambiado: alguien ha modificado una rama del CRM o una etiqueta de versión. Déjelas como estaban o vincule un repositorio vacío.",
  repository_rejects: "El repositorio git rechaza lo que envía el CRM. Compruebe que las ramas del CRM no estén protegidas.",
  repository_key_needed: "La dirección ha cambiado: introduzca la clave de acceso de este repositorio.",
  settings_locked: "Los ajustes están bloqueados aquí. Se modifican en una copia.",
  only_in_copy: "Esto se cambia en un entorno de prueba y después se aplica en producción.",
  only_people: "Solo una persona puede hacerlo, desde la pantalla.",
  anonymised: "Esta persona está anonimizada: su ficha ya no se puede modificar.",
  records_paused: "Se están actualizando los ajustes. La introducción de datos vuelve en un momento: lo que ha escrito sigue aquí.",
  no_open_batch: "Los ajustes de esta copia ya no se están modificando.",
  copy_behind: ({ version }) => `Esta copia no tiene los últimos ajustes (versión ${version}). Tómelos primero desde la página de la copia.`,
  other_batch_open: ({ environment, since }) => `Los ajustes se están modificando en la copia «${environment}», desde ${sinceDay(since, (day) => `el ${day}`)}. Solo una copia a la vez puede cambiarlos.`,
  batch_open: "Los ajustes de este entorno se están modificando. Termine y después cópielo.",
  copy_in_progress: "Una copia de este entorno no está terminada. Espere a que esté lista o abandónela.",
  nothing_to_apply: "Este entorno ya tiene esta versión.",
  version_changed: "Esta copia ha cambiado mientras tanto. Mire de nuevo lo que va a cambiar.",
  update_in_progress: "Se están actualizando los ajustes. Espere a que termine.",
  used_settings: "Unas fichas usan un ajuste que desaparece. Indique qué hacer con él.",
  several_values: ({ count }) =>
    `${plural(count, "ficha tiene", "fichas tienen")} varios valores: corríjalos primero.`,
  several_values_of: ({ name, count }) =>
    `«${titleText(name)}»: ${plural(count, "ficha tiene", "fichas tienen")} varios valores. Corríjalos primero.`,
  duplicates_of: ({ name, duplicates }) =>
    `«${titleText(name)}»: ${plural(duplicates.count, "ficha está duplicada", "fichas están duplicadas")}. Corríjalas primero.`,
  value_taken: "Otra ficha acaba de tomar este valor.",
  copy_refuses: "Esto no se hace en una copia, sino en producción.",
  no_repository: "Para crear una copia hace falta un repositorio git: guarda cada versión de sus ajustes.",
  no_copy_resources: "Su cuenta de cliente todavía no tiene derecho a copias. El administrador del CRM puede asignarle algunas.",
  copy_limit_reached: ({ max }) => `Su cuenta de cliente ha alcanzado su límite: ${plural(max, "copia", "copias")}. El administrador del CRM puede aumentarlo.`,
  copy_space_full: "A sus copias no les queda espacio. Pídalo al administrador del CRM.",
  copy_name_taken: "Un entorno ya tiene este nombre.",
  person_expected: "Solo una persona conectada puede crear una copia.",

  key_format: "Clave: una letra y después letras sin acentos, cifras o guiones bajos.",
  key_taken: ({ key }) => `La clave «${key}» ya está en uso.`,
  column_exists: ({ name, table }) =>
    // Not the table of an object that the company made.
    table in TABLES
      ? `El campo «${name}» ya existe en la tabla ${tableName(table)}.`
      : `El campo «${name}» ya existe.`,
  property_exists: ({ name, archived }) =>
    `La propiedad «${name}» ya existe.${archived ? " Está archivada: restáurela." : ""}`,
  property_used: "Hay fichas que usan esta propiedad: archívela.",
  table_busy: "Hay personas trabajando en estas fichas ahora mismo. Vuelva a intentarlo en un momento.",
  too_many_properties: "Esta tabla ha alcanzado su número máximo de propiedades.",
  nested_only_in_groups: "Solo un grupo de campos puede contener otros.",
  link_mismatch: "Elija el objeto al que lleva este campo.",
  link_not_here: "Un grupo de campos no puede contener un enlace a un objeto.",
  group_not_here: "Un evento no contiene grupos de campos.",
  event_key_taken: ({ key, name, module, archived }) =>
    `La clave «${key}» ya es la del evento «${named(name)}», en el módulo «${named(module)}»${archived ? ", que está archivado" : ""}. Elija otro nombre en inglés.`,
  unknown_workflow: ({ key }) => `El workflow «${key}» ya no existe en este módulo.`,
  unknown_business_event: "Este evento ya no existe.",
  event_out_of_reach: ({ module }) =>
    `Este módulo no dice que necesita el módulo «${module}», que aporta este evento.`,
  event_not_filled: () => "Algunos lugares activan este evento sin rellenar este campo.",
  type_in_use: "Hay fichas que ya tienen un valor en este campo: se perdería con otro tipo. Archive este campo y cree otro.",
  group_stays: "Un grupo de campos no cambia de tipo, y ningún otro campo se convierte en grupo.",
  unknown_schema: "Este grupo de campos no existe.",
  schema_in_itself: "Un grupo no puede contenerse a sí mismo.",
  table_schema: "Los campos de una tabla no pueden servir de grupo.",
  no_custom_properties: "Esta tabla no admite propiedades.",
  unknown_property: "Esta propiedad no existe.",
  list_expected: "Se espera una lista.",
  too_many_items: ({ max }) => `${number(max)} valores como máximo.`,
  text_expected: "Se espera un texto.",
  number_expected: "Se espera un número.",
  boolean_expected: "Se espera sí o no.",
  date_expected: "Se espera una fecha.",
  file_expected: "Se espera un archivo.",
  file_not_here: "Un archivo no va ni en un grupo de campos ni en un evento.",
  group_expected: "Se espera un grupo de campos.",
  unknown_record: "Esta ficha no existe, o usted no puede verla.",
  linked_record_archived: "Esta ficha está archivada: elija otra.",
  linked_record_off_guard: ({ guard }) => `Esta ficha no cumple «${named(guard)}».`,
  not_reference: "Elija un dato entregado con el módulo.",
  reference_linked: ({ name }) => `«${name}» tiene un enlace a este dato. Retírelo primero.`,

  unknown_account: "Esta cuenta no existe.",
  group_in_itself: "Una cuenta no puede depender de sí misma, ni de una cuenta que ya depende de ella.",

  list_mismatch: "Elija una lista de valores.",
  list_exists: ({ name }) => `La lista «${name}» ya existe: elíjala o cambie el nombre.`,
  list_used: "Un campo usa esta lista: no se puede eliminar.",
  list_has_fields: ({ count }) => objects.listStays(count),
  supplied_by_crm: "Incluido en el CRM: no se puede eliminar.",
  personal_by_module: "Puesto por el módulo: esta marca no se puede quitar.",
  of_another_module: links.elsewhere,
  field_has_values: "Hay fichas que ya tienen un valor: este campo se archiva, no se elimina.",
  only_on_screen: "Por ahora, solo una persona puede hacerlo, en la pantalla.",
  duplicate_value: "Este valor ya está elegido.",
  unknown_value: "Este valor no existe.",
  value_archived: "Este valor se retiró de la lista, solo o con el que lo contiene.",
  value_key_format: "Clave: minúsculas sin acentos, cifras o guiones bajos.",
  value_exists: ({ name, withdrawn }) =>
    `«${name}» ${withdrawn ? "se retiró de esta lista: repóngalo." : "ya existe en esta lista."}`,
  value_in_itself: "Un valor no puede situarse en sí mismo.",
  too_many_levels: ({ max }) => `La jerarquía tiene ${max} niveles como máximo.`,
  last_value: "Debe quedar al menos un valor.",

  module_key_taken: ({ key, name, archived }) =>
    archived
      ? "Un módulo archivado ya tiene esta clave. Restablézcalo o elija otro nombre en inglés."
      : `La clave «${key}» ya es la del módulo «${named(name)}». Cambie el nombre en inglés.`,
  module_key_reserved: ({ key }) =>
    `La clave «${key}» está reservada al CRM. Cambie el nombre en inglés.`,
  module_exists: ({ name }) => `Ya hay un módulo que se llama «${name}»: elija otro nombre.`,
  unknown_module: ({ key }) => `El módulo «${key}» ya no existe.`,
  module_circle: ({ path }) => {
    const names = path.map(named);
    const [from, to] = [names[0], names.at(-1)];
    const between = names.slice(1, -1).map((name) => `«${name}»`);
    if (names.length < 2) return "Un módulo no puede necesitarse a sí mismo.";
    if (between.length === 0) {
      return `«${from}» ya necesita «${to}». Dos módulos no pueden necesitarse el uno al otro.`;
    }
    const through = enumeration(between);
    return `«${from}» ya necesita «${to}», a través de ${through}. Dos módulos no pueden necesitarse el uno al otro.`;
  },
  module_in_use: ({ by, uses }) =>
    `«${named(by)}» todavía usa este módulo: ${things(uses)}. Retírelo primero.`,
  module_archived: "Este módulo está archivado: restablézcalo primero.",
  module_needed: ({ by, archived, uses }) => {
    if (archived) {
      return `El módulo «${named(by)}», también archivado, necesita este. Elimínelo primero definitivamente.`;
    }
    return uses.length > 0
      ? `El módulo «${named(by)}» necesita este: ${things(uses)}. Elimine primero «${named(by)}», o retire eso, y después desmarque este módulo en «Necesita».`
      : `El módulo «${named(by)}» necesita este. Elimine primero «${named(by)}», o desmarque este módulo en «Necesita».`;
  },
  guard_needed: ({ guard, by, used }) =>
    `El guard «${named(guard)}» también se iría, pero ${owner(by)} lo usa: ${thing(used)}. Retírelo primero de ahí.`,
  object_needed: ({ by, used }) =>
    `${capital(owner(by))} todavía lo usa: ${thing(used)}. Retire primero ese vínculo.`,
  object_key_taken: ({ key, name, archived }) =>
    archived
      ? "Un objeto archivado ya tiene esta clave. Restablézcalo o elija otro nombre en inglés."
      : `La clave «${key}» ya es la del objeto «${named(name)}». Cambie el nombre en inglés.`,
  object_key_reserved: ({ key }) =>
    `La clave «${key}» está reservada al CRM. Cambie el nombre en inglés.`,
  object_exists: ({ name }) => `Ya hay un objeto que se llama «${name}»: elija otro nombre.`,
  unknown_object: "Este objeto ya no existe.",
  object_out_of_reach: ({ module }) =>
    module === "base"
      ? "Este objeto es del módulo de base: márquelo en «Necesita»."
      : `Este objeto es de otro módulo, de clave «${module}».`,
  table_key_taken: ({ key, name }) =>
    name
      ? `La clave «${key}» ya es la de «${ownName(name)}», en este objeto. Cambie el nombre en inglés.`
      : `La clave «${key}» está reservada al CRM. Cambie el nombre en inglés.`,
  table_exists: ({ name }) => `Una tabla de este objeto ya se llama «${name}»: elija otro nombre.`,
  archived_record: "Esta ficha está archivada: restáurela para cambiarla.",
  record_merged: "Esta ficha se ha fusionado en otra: ya no cambia.",
  merge_choice: "Elija cuál conservar.",
  merged_with_its_group: "Una cuenta no se puede fusionar con su cuenta principal. Sepárelas primero.",
  merge_same_record: "Elija otra ficha: es la misma.",
  merge_archived: "Una ficha archivada no se puede fusionar.",
  merge_unseen: "Hay que ver las dos fichas para fusionarlas.",
  specialization_inactive: ({ specialization, guard }) =>
    `«${named(specialization)}» no se aplica a esta ficha${guard ? `: no cumple «${named(guard)}»` : ""}. Su información ya no se puede modificar.`,
  only_for_specialization: "Solo una especialización puede tener un guard.",
  duplicate: ({ fields, record }) =>
    `Otra ficha ya tiene ${fields.length === 1 ? "el mismo valor" : "los mismos valores"} en ${quotedAll(fields)}${record ? `: ${record.name}` : ""}.`,
  archived_twins: () => "Una ficha archivada ya tiene estos valores.",
  duplicates_exist: ({ duplicates }) =>
    `Estos ajustes aún no sirven: ${plural(duplicates.count, "ficha está duplicada", "fichas están duplicadas")}.`,
  not_comparable: "Este campo no se puede comparar.",
  duplicate_rule_exists: ({ name }) => `Ya hay una regla llamada «${name}». Elija otro nombre.`,
  rule_field_missing: ({ rule }) => `La regla «${named(rule)}» compara un campo que no existe.`,
  retention_date_missing: ({ object }) => `La conservación de «${named(object)}» se cuenta a partir de una fecha que no existe.`,
  rule_list_missing: ({ rule }) => `La regla «${named(rule)}» ignora las palabras de una lista que no existe.`,
  similar_records: () => "Algunas fichas se parecen a esta: no se ha guardado nada.",
  list_out_of_reach: ({ name, module }) =>
    module === "base"
      ? `El campo «${named(name)}» usa una lista del módulo básico: márquelo en «Necesita».`
      : `El campo «${named(name)}» usa una lista de otro módulo, de clave «${module}»: márquelo en «Necesita».`,
  needed_module_missing: ({ name, needed }) =>
    `«${named(name)}» necesita un módulo que falta, con la clave «${needed}». Añádalo también o desmárquelo en el entorno de prueba.`,

  not_approvable: "Este campo no puede ser aprobado por otra persona.",
  changes_wait: ({ count }) =>
    `${count} ${Number(count) === 1 ? "cambio de este campo espera" : "cambios de este campo esperan"} una aprobación: indique si hay que aceptar o anular.`,
  not_author: "Solo la persona que solicitó este cambio puede retirarlo.",
  own_change: "Nadie aprueba su propio cambio.",
  not_approver: "Su rol no permite aprobar este cambio.",
  change_decided: "Este cambio ya no está pendiente: alguien ya respondió.",
  own_change_alone: "Usted es la única persona de la empresa: confirme que aprueba su propio cambio.",
  calculated: "Este campo es calculado: no se puede escribir a mano.",
  not_with_formula: "Este ajuste no va con un campo calculado.",
  formula_not_here: "Solo se puede calcular un campo situado directamente en una ficha o en una tabla vinculada.",
  formula_pieces: "Este cálculo no se puede leer. Compóngalo con los botones.",
  formula_sign_missing: "Falta un signo entre dos valores.",
  formula_value_missing: "Falta un valor.",
  formula_parenthesis: "Un paréntesis no está abierto o no está cerrado.",
  formula_too_deep: "Demasiados cálculos unos dentro de otros.",
  formula_not_numbers: ({ left, right }) => `Solo se pueden sumar, restar, multiplicar y dividir números. Aquí: ${formulas.kinds[left]} y ${formulas.kinds[right]}.`,
  formula_kind: ({ expected, found }) => `Aquí hace falta ${formulas.kinds[expected]}, y no ${formulas.kinds[found]}.`,
  formula_result: ({ expected, found }) => `El cálculo da ${formulas.kinds[found]}, pero el campo espera ${formulas.kinds[expected]}.`,
  formula_guard_personal: "Este guard depende de la persona conectada, pero el resultado es el mismo para todos.",
  formula_chain: ({ max }) => `Este cálculo sigue a demasiados otros, uno tras otro. El máximo es ${max}.`,
  formula_loop: ({ path }) => `Este cálculo depende de sí mismo: ${path.map(named).join(" → ")}.`,
  formula_personal: ({ field }) => `El campo «${named(field)}» dice quién es alguien: solo sirve en los cálculos de su propia ficha.`,
  formula_broken: ({ field, why }) => `El cálculo de «${named(field)}» dejaría de funcionar: ${why}`,
  number_not_here: "Solo un campo situado directamente en una ficha o una tabla vinculada puede recibir un número automático.",
  not_with_number: "Este ajuste no es compatible con un número automático.",
  counter_fixed: "El nombre de un contador ya no cambia: hay reglas que lo usan.",
  counter_unknown: ({ counter }) => `Ningún contador se llama «${counter}».`,
  counter_used: ({ of }) => `La regla de «${named(of)}» cuenta con este contador: corríjala primero.`,
  number_rule_wrong: ({ line, detail }) => `La regla está mal escrita${line ? `, línea ${line}` : ""}${detail ? `: ${detail}` : "."}`,
  number_rule_failed: ({ of, detail }) => `La regla de «${named(of)}» no da ningún número para esta ficha${detail ? `: ${detail}` : "."} Un administrador debe corregir la regla.`,
  number_given: "Este número lo da el CRM: ya no cambia.",
  number_taken: ({ number, record }) => `«${number}» ya existe${record ? `: ${record.name}` : ""}.`,
  numbers_taken: ({ count, last }) => `${count} números seguidos ya están ocupados, hasta ${last}. La ficha no se ha guardado. Un administrador avanza «Próximo número», o corrige la regla si siempre da el mismo valor.`,
  records_numbered: ({ count }) => plural(count, "ficha ya existe y recibirá un número: hay que confirmarlo.", "fichas ya existen y recibirán un número: hay que confirmarlo."),
  values_replaced: ({ count }) => plural(count, "valor escrito a mano se sustituiría: hay que confirmarlo.", "valores escritos a mano se sustituirían: hay que confirmarlo."),
  not_maskable: "Solo se puede ocultar un campo de texto añadido a una ficha, con un único valor.",
  masked_in_reference: "Un campo oculto no puede estar en los datos de referencia.",
  unmasking: "Los valores de este campo dejarán de estar ocultos: hay que confirmarlo.",
  follows_again: ({ consequences }) =>
    `Esta especialización seguirá de nuevo los derechos de la ficha, hay que confirmarlo: ${named(consequences)}`,
  mask_typed: "Escriba el valor entero, sin los puntos.",
  rule_mismatch: "Esta regla no corresponde a este tipo de campo.",
  limits_reversed: "El máximo es menor que el mínimo: no se aceptaría ningún valor.",
  unknown_norm: "Esta norma no existe.",
  norm_exists: ({ name }) => `La norma «${name}» ya existe: elíjala o cambie el nombre.`,
  norm_used: "Un campo usa esta norma: no se puede eliminar.",
  pattern_syntax: ({ problem }) => `Regla mal escrita: ${patternProblems[problem]}`,
  pattern_too_big: "Esta regla es demasiado pesada de comprobar. Escríbala de forma más sencilla.",
  example_refused: "El ejemplo no respeta la regla.",
  off_norm: ({ messages, example }) => `${sentence(named(messages))} Ejemplo: ${example}`,
  off_format: (refusal) => offFormat(refusal, formats),
  norm_too_slow: "Esta ficha tiene demasiados valores que comprobar a la vez. Guárdelos en varias veces.",
  number_out_of_range: ({ min, max }) =>
    min === null
      ? `Como máximo ${number(max!)}.`
      : max === null
        ? `Como mínimo ${number(min)}.`
        : `Entre ${number(min)} y ${number(max)}.`,
  date_out_of_range: ({ min, max }) =>
    min === null
      ? `No después ${ofDay(max!)}.`
      : max === null
        ? `No antes ${ofDay(min)}.`
        : `Entre ${day(min)} y ${day(max)}.`,

  already_linked: "Este contacto ya está vinculado a esta cuenta.",
  already_there: "Este contacto ya lo tiene.",

  file_too_big: ({ megabytes }) => `Este archivo es demasiado grande: ${number(megabytes)} MB como máximo.`,
  file_too_heavy: "Este archivo contiene demasiados datos una vez abierto. Divídalo en varios.",
  file_empty: "Este archivo está vacío: necesita una fila de títulos y al menos una fila más.",
  file_protected: "Este archivo está protegido con contraseña. Guarde una copia sin contraseña.",
  file_unreadable: "No se puede leer este archivo. Guárdelo como .xlsx o .csv.",
  too_many_rows: ({ max }) => `Este archivo tiene demasiadas filas: ${number(max)} como máximo.`,
  too_many_columns: ({ max }) => `Este archivo tiene demasiadas columnas: ${number(max)} como máximo.`,
  cell_too_long: ({ row, max }) => `Una celda de la fila ${number(row)} es demasiado larga: ${number(max)} caracteres como máximo.`,
  sheet_missing: ({ name, sheets }) => `Este archivo no tiene la hoja «${name}». Tiene: ${list(sheets)}.`,
  no_space_for_file: "No queda espacio suficiente para este archivo. No se ha importado nada.",
  import_exists: ({ name }) => `La importación «${name}» ya existe.`,
  object_not_filled: "Este objeto no se puede rellenar con una importación.",
  object_gone: "El objeto que rellena esta importación ya no existe.",
  required_without_column: ({ fields }) => `Ninguna columna rellena lo que es obligatorio: ${quotedAll(fields)}.`,
  field_twice: ({ name }) => `Otra columna ya va en «${named(name)}».`,
  column_twice: ({ name }) => `La columna «${name}» aparece dos veces.`,
  fixed_gone: ({ name }) => `El valor elegido para «${named(name)}» ya no existe: elija otro.`,
  preset_gone: "El preset de esta importación se ha eliminado: elija otro o «Ningún preset».",
  preset_not_offered: "Su perfil no ofrece este preset: elija otro o «Ningún preset».",
  preset_value_gone: ({ preset, name }) => `El preset «${named(preset)}» da a «${named(name)}» un valor que ya no existe: corrija el preset, elija otro o «Ningún preset».`,
  no_column_used: "Indique al menos adónde va una columna.",
  nothing_to_fill: "No hay ningún objeto que pueda rellenar. Una importación rellena los objetos creados en «Módulos».",
  found_by_nothing: "Indique por qué campo se encuentra la ficha.",
  never_emptied: "Este campo es obligatorio: una celda vacía no puede vaciarlo.",
  word_without_value: ({ word }) => `«${word}» va en un valor que ya no está en la lista.`,
  fields_gone: ({ columns }) => `Estas columnas van en un campo que ya no existe: ${list(columns)}. Revise la configuración.`,
  columns_missing: ({ columns }) => `No se ha importado nada: al archivo le falta ${list(columns)}.`,
  sender_gone: "La persona o la conexión que envió este archivo ya no tiene acceso a la empresa.",
  import_archived: "Esta importación se ha retirado.",
  import_running: "Esta importación todavía está procesando un archivo. Espere a que termine.",
  trial_running: "La prueba no ha terminado.",
  import_changed: "La configuración de esta importación ha cambiado. Vuelva a lanzarla con el archivo.",
  nothing_to_import: "Este archivo no crearía ni modificaría ninguna ficha.",
  already_imported: "Este archivo ya se ha importado.",
  rows_gone: "El contenido de estas filas ya no se conserva.",
  nothing_refused: "No se ha rechazado ninguna fila.",
  not_imported_yet: "Importe primero este archivo.",
  row_settled: "Alguien acaba de resolver esta fila. Vuelva a la lista de rechazos.",
  row_emptied: "El contenido de esta fila ya no se conserva. Envíe de nuevo el archivo o abandone la fila.",
  choice_refused: ({ why }) => `Esta elección no es posible. ${why ?? ""}`,
  nothing_to_choose: "Ya no queda ninguna línea por decidir.",
  none_looks_like_only_one: "Ninguna línea por decidir se parece a una sola ficha activa: elija línea por línea.",
  choose_first: "Todas las fichas que se crearían o cambiarían están por decidir: elija primero para al menos una línea.",
  confirm_changed: ({ record }) => `La ficha${record ? ` «${record}»` : ""} ha cambiado desde este archivo.`,
  column_not_used: ({ name }) => `Esta importación no lee la columna «${name}».`,
  masked_column_moved: ({ columns }) => `Lo que contiene esta columna está oculto: ${list(columns)}. Ahora va a un campo que no lo está: solo la persona que envió el archivo puede resolver estas filas.`,
  not_last_run: "Solo se puede anular el último envío de una importación.",
  already_undone: "Esta importación ya está anulada.",
  nothing_to_undo: "Esta importación no ha creado ni modificado ninguna ficha.",

  nothing_to_export: "No hay nada que exportar.",
  too_many_lines: ({ count, most }) => `${number(count)} líneas: la exportación se detiene en ${number(most)}.`,
  export_running: "Hay otra exportación en curso. Espere a su archivo.",
  views_read: () => "Hay conexiones que leen lo que está cambiando: no se ha guardado nada.",
  setting_used: ({ used_by }) =>
    `Hay ajustes que lo usan: ${used_by.map(({ labels }) => `«${named(labels)}»`).join(", ")}. Archívelo, o cámbielos antes.`,
  guard_key_format: "Clave: minúsculas sin acentos, cifras o guiones bajos.",
  guard_key_taken: ({ key }) => `La clave «${key}» ya está ocupada.`,
  guard_exists: ({ name }) => `El guard «${name}» ya existe para este tipo de ficha.`,
  unknown_guard: "Este guard no existe para este tipo de ficha.",
  unknown_record_type: "Este tipo de ficha no existe.",
  no_condition: "Añada al menos una condición.",
  too_many_conditions: ({ max }) => `${number(max)} condiciones como máximo.`,
  too_many_group_levels: ({ max }) => `${number(max)} niveles de grupos como máximo.`,
  group_in_relation: "Las condiciones sobre un objeto relacionado forman un solo grupo.",
  chained_relations: "Una condición solo sigue una relación.",
  unknown_condition_group: ({ key }) => `Ningún grupo de condiciones tiene la clave «${key}».`,
  unknown_information: ({ key }) => `La información «${key}» no existe.`,
  unknown_relation: ({ key }) => `La relación «${key}» no existe.`,
  unsuited_comparison: "Esta comparación no va con esta información.",
  value_needed: "Elija un valor.",
  unsuited_value: "Valor por rellenar o corregir.",
  unknown_list_value: ({ key }) => `El valor «${key}» no existe en esta lista.`,
  no_other_record: "Este guard no compara con otra ficha.",
  other_record_needed: "Este guard necesita otra ficha, que no existe aquí.",

  element_key_format: "Clave: minúsculas sin acentos, cifras o guiones bajos.",
  widget_key_taken: ({ key }) => `La clave «${key}» ya está ocupada.`,
  unknown_component: ({ key }) => `El componente «${key}» no existe.`,
  unknown_widget: ({ key }) => `El widget «${key}» no existe.`,
  unknown_place: ({ key }) => `Este componente no tiene el espacio «${key}».`,
  place_empty: "Hay que rellenar este espacio.",
  too_many_in_place: ({ max }) => `${number(max)} como máximo en este espacio.`,
  unsuited_information: "Este tipo de información no va en este espacio.",
  unsuited_calculation: "Este cálculo no va con esta información: una suma o una media necesita un número.",
  unsuited_order: "No se puede ordenar por esta información.",
  unsuited_setting: "Este ajuste no existe para este componente.",
  button_needed: "Elija lo que desencadena el botón.",
  button_value_unsuited: "Este valor no es adecuado para este campo del evento.",
  not_awaited: "Ya nada espera este evento en esta ficha: ha avanzado desde entonces. Recargue la página.",
  button_value_refused: ({ name }) =>
    `«${named(name)}» no tiene un valor que el evento acepte. Corrija la ficha, o pregunte a quien configuró este botón.`,
  role_not_allowed: "Solo algunos roles pueden hacer clic en este botón.",
  steps_needed: "Elija los pasos.",
  step_count: ({ min, max }) => `De ${number(min)} a ${number(max)} pasos.`,
  object_kept: "Está colocado en una ficha: conserva su objeto.",
  widget_placed: ({ otherwise }) => named(otherwise) || "Está colocado en fichas. Retírelo primero de ahí.",
  confirmation_needed: "Primero hay que confirmarlo.",
  path_not_from_central: "En esta página, todo parte de la ficha mostrada.",
  path_start_needed: "Elija el objeto del que parte el camino.",
  path_too_long: ({ max }) => `${number(max)} relaciones como máximo.`,
  path_leads_elsewhere: "Este camino no lleva al objeto del widget.",
  single_record_needed: "Este widget muestra una sola ficha, y este camino puede dar varias.",
  report_is_table: "Esta página solo recibe informes: widgets «Tabla».",
  too_many_section_levels: ({ max }) => `${number(max)} niveles de secciones como máximo.`,
  section_inside_itself: ({ key }) => `La sección «${key}» no puede estar dentro de sí misma.`,
  element_twice: ({ key }) => `La clave «${key}» se usa dos veces en esta página.`,
  too_many_elements: ({ max }) => `${number(max)} elementos como máximo en una página.`,
  tabs_or_content: "Una sección tiene pestañas o contenido, no ambos.",
  unknown_container: ({ key }) =>
    `Ninguna sección ni pestaña de esta página tiene la clave «${key}».`,
  unsuited_container:
    "Una pestaña va en una sección en pestañas, una sección en la página, en una pestaña o en otra sección, y lo demás en una sección sin pestañas.",
  widget_kept_away: ({ otherwise }) => named(otherwise),
  unknown_supplied: ({ key }) => `Ningún módulo proporciona «${key}» a esta página.`,
  unknown_tab: ({ key }) => `La pestaña «${key}» no existe en esta página.`,
  unknown_step: ({ key }) => `El paso «${key}» no existe.`,
  no_central_record: "Esta página no muestra ninguna ficha: un guard no tiene nada que comprobar aquí.",
  page_key_taken: ({ key, name }) =>
    `La clave «${key}» ya es la de la página «${named(name)}». Cambie el nombre en inglés.`,
  page_exists: ({ name }) => `Ya hay una página de este módulo que se llama «${name}»: elija otro nombre.`,
  unknown_menu_entry: "Esta entrada ya no está en el menú. Elija otra.",
  menu_one_level: "El menú solo tiene un nivel debajo del primero: elija una entrada del primer nivel.",
  unknown_page: () => "Esta página ya no existe. Elija otra.",
  page_lacks_object: ({ name }) => `La página «${named(name)}» muestra una lista de fichas que no existe aquí.`,
  widget_out_of_reach: ({ module }) =>
    module === "base"
      ? "Un widget usa el módulo básico: márquelo en «Necesita»."
      : `Un widget usa otro módulo, de clave «${module}»: márquelo en «Necesita».`,
  form_out_of_reach: ({ by, module }) =>
    module === "base"
      ? `El módulo de clave «${by}» no dice que necesita el módulo básico: márquelo en su «Necesita» o elija otra forma.`
      : `Esta forma es del módulo de clave «${module}»: márquelo en «Necesita» del módulo de clave «${by}» o elija otra forma.`,
  layout_format: ({ detail }) => `Esta parte de la ficha está mal escrita: ${detail}`,
  layout_changed: ({ by }) => `${by ?? "Alguien"} ha cambiado esta página mientras tanto. Vuelva a cargarla.`,
  widget_changed: ({ by }) => `${by ?? "Alguien"} ha cambiado un widget de esta página mientras tanto. Vuelva a cargarla.`,

  code_syntax: ({ line, message }) => `Línea ${number(line)}: este código no se puede leer (${message}).`,
  code_unknown_place: ({ line, place, places }) =>
    `Línea ${number(line)}: ${forms.unknownPlace(place, places)}`,
  code_import_unknown: ({ line, name }) => `Línea ${number(line)}: «${name}» no es un archivo de esta forma. Póngalo al lado: nada viene de internet.`,
  code_import_computed: ({ line }) => `Línea ${number(line)}: un import da el nombre del archivo, entre comillas.`,
  code_circle: ({ line, name }) => `Línea ${number(line)}: «${name}» y este archivo se importan mutuamente.`,
  code_draws_nothing: "El código no da ningún dibujo a «widget».",
  file_name: ({ name }) => `Este nombre de archivo no vale: «${name}». Letras sin acentos, cifras, y .ts, .js o .mjs al final.`,
  too_many_files: ({ max }) => `${number(max)} archivos como máximo para una forma.`,
  code_too_long: ({ max }) => `El código supera el límite: ${number(max / 1_048_576)} MB para todos los archivos.`,
  form_key_taken: ({ key }) => `La clave «${key}» ya la usa otra forma de este módulo.`,
  form_changed: ({ by }) => `${by ?? "Alguien"} ha cambiado esta forma mientras tanto. Vuelva a cargarla.`,
  places_used: ({ widgets }) =>
    `Hay widgets afectados: ${enumeration(widgets.map(({ labels }) => `«${named(labels)}»`))}.`,
  action_refused: ({ action }) => `Esta forma no tiene derecho a hacer esto: ${named(action)}.`,
  code_not_accepted: ({ name }) => `El código de «${named(name)}» no está aceptado, o acaba de cambiar. Vuelva a leerlo.`,
  code_stopped: "Este widget está detenido: su código ha cambiado desde que se aceptó. Avise a un administrador.",

  address_unreadable: "Esto no es una dirección web.",
  address_not_public: "Esta dirección lleva a una red privada, o no existe. El CRM solo llama a sitios públicos.",
  body_not_written: ({ media }) => `Este método espera un contenido «${media}», que el CRM no sabe escribir.`,
  access_not_known: ({ name }) => `Este método pide un acceso que el CRM no sabe dar: ${name}.`,
  external_contract_unknown: "Este contrato externo no existe, o ya no existe.",
  external_method_unknown: "El contrato no tiene este método, o ya no lo tiene.",
  part_out_of_reach: ({ module }) =>
    `Este elemento está en ${module === "base" ? "el módulo de base" : `el módulo de clave «${module}»`}, que no está marcado en «Necesita».`,
  input_taken: ({ key }) => `La ficha ya tiene un campo «${key}». Cambie el nombre en inglés.`,
  service_script_wrong: ({ line, column }) => `Script incorrecto${line === null ? "" : `: error en la línea ${number(line)}${column === null ? "" : `, columna ${number(column)}`}`}.`,
  service_key_taken: ({ key }) => `Otro servicio de este módulo ya tiene la clave «${key}».`,
  part_key_twice: ({ key }) => `La clave «${key}» se usa dos veces. Cambie el nombre en inglés.`,
  too_many_parts: ({ max }) => `${number(max)} como máximo.`,
  unknown_input: ({ key }) => `El servicio no recibe «${key}».`,
  unknown_output: ({ key }) => `El servicio no guarda «${key}».`,
  unknown_service: "Este servicio ya no existe.",
  context_missing: "Elija primero sobre qué trabaja el servicio.",
  context_unknown: "Aquello sobre lo que trabaja el servicio no existe, o ya no existe.",
  service_changed: "Alguien acaba de cambiar este servicio",
  service_in_use: ({ used_by }) => `Este servicio lo usa: ${uses(used_by)}.`,
  service_needed: ({ used_by }) => `Este servicio ya no podría rellenar ${uses(used_by)}.`,
  service_unsuited: "Para rellenar una tabla, un servicio solo lee y recibe un único texto.",
  service_out_of_reach: ({ by, module }) =>
    module === "base"
      ? `El módulo de clave «${by}» no ha marcado el módulo de base en «Necesita».`
      : `El módulo de clave «${by}» no ha marcado el de clave «${module}» en «Necesita».`,
  unknown_fill_target: "Un servicio no puede rellenar esta tabla.",
  field_filled_twice: "Este campo ya recibe algo.",
  storage_secret_unreadable: "El CRM ya no puede leer el secreto de este almacenamiento: su clave CRM_SECRET_KEY ha cambiado. Vuelva a poner la clave anterior o escriba de nuevo el secreto más abajo.",
  storage_unexpected: "Se ha producido un error en la máquina del CRM. El detalle está en el registro del servidor.",
  service_silent: "El servicio no responde, o demasiado despacio.",
  service_not_public: "La dirección del servicio ya no lleva a un sitio público.",
  service_key_missing: "Falta la clave de acceso en este entorno.",
  service_site_to_approve: ({ site }) => `El sitio ${site} aún no está validado: no ha salido nada.`,
  service_key_refused: "El servicio rechaza la clave de acceso.",
  service_refuses: ({ status }) => `El servicio rechaza la petición (código ${status}).`,
  service_too_large: "El servicio envía una respuesta demasiado grande.",
  service_unreadable: "El servicio envía una respuesta que estos ajustes no saben leer.",
  service_script: ({ script, why, line, column }) => {
    const which = { parameters: "de los parámetros", body: "del cuerpo", keep: "de lo que se guarda" }[script];
    const at = line === null ? "" : ` (línea ${number(line)}${column === null ? "" : `, columna ${number(column)}`})`;
    if (why === "data") return `El script ${which} no funciona con estas informaciones${at}.`;
    if (why === "too_heavy") return `El script ${which} ocupa demasiado tiempo o espacio${at}.`;
    return `El script ${which} es incorrecto${at}.`;
  },
  service_unfit: ({ faults }) => {
    if (faults.length === 0) return "El CRM no ha podido comparar lo que se envía con el contrato. No se ha enviado nada.";
    const told = {
      missing: (field: string) => `«${field}» es obligatorio, y el script no lo da.`,
      type: (field: string) => `«${field}» no es del tipo esperado.`,
      unknown: (field: string) => `«${field}» no existe en el contrato.`,
      value: (field: string) => `«${field}» tiene un valor que el contrato no acepta.`,
    };
    return faults.map(({ field, wrong }) => told[wrong](field || "el contenido")).join(" ");
  },
  service_method_gone: ({ method }) => `El contrato ya no tiene el método «${method}». No se ha enviado nada.`,
  service_too_many_calls: "Demasiadas llamadas a servicios en poco tiempo. Espere un minuto.",
  rust_refused: ({ message }) => `«${named(message)}»`,
  rust_crashed: "El servicio se ha detenido en pleno cálculo. No se ha guardado nada.",
  rust_too_long: ({ seconds }) => `El servicio ha superado ${number(seconds)} segundos: se ha detenido.`,
  rust_too_much_memory: ({ mebibytes }) => `El servicio ha superado ${number(mebibytes)} MB de memoria: se ha detenido.`,
  rust_answer_wrong: ({ field }) =>
    field ? `El servicio no ha devuelto «${named(field)}» como estaba anunciado. Avise a su desarrollador.` : "El servicio no ha respondido como estaba anunciado. Avise a su desarrollador.",
  rust_values_too_big: "Los valores dados al servicio son demasiado largos.",
  rust_file_missing: "Falta el archivo de este servicio en este CRM. Elija de nuevo su versión para recuperarlo.",
  rust_file_asks: ({ what }) => `Este archivo pide salir de su caja (${what.join(", ")}). Un servicio del CRM solo calcula.`,
  rust_service_to_choose: ({ services }) => `Este paquete contiene varios servicios: ${services.join(", ")}. Elija uno.`,
  rust_service_gone: ({ service }) => `Esta versión ya no tiene el servicio «${service}».`,
  rust_change_used: ({ used_by }) => `Esta versión quita lo que usa ${uses(used_by)}. Quítelo primero de ahí.`,

  automation_key_taken: ({ key, name }) =>
    `La clave «${key}» ya es la del automatismo «${named(name)}» de este módulo.`,
  automation_exists: ({ name }) => `Este módulo ya tiene un automatismo «${name}».`,
  automation_changed: ({ by }) => `${by ?? "Alguien"} acaba de cambiar este automatismo`,
  box_missing: "Añada al menos una casilla.",
  box_key_taken: ({ key }) => `La clave «${key}» ya es la de otra casilla.`,
  arrow_twice: "Una flecha ya sale de esta casilla en ese momento.",
  no_such_box: "Elija la casilla a la que ir.",
  box_out_of_reach: () => "Ninguna flecha lleva a esta casilla. Vincúlela a otra o elimínela.",
  return_without_limit: "Esta flecha vuelve atrás. Elija cuántas veces como máximo y qué sigue después.",
  exit_returns: "Esto vuelve atrás sin fin. Elija una casilla que no regrese.",
  box_done_after: ({ rank }) => `Este valor viene de la casilla ${rank}, que siempre se hace después de esta.`,

  // Each rule tells it in the words of the company.
  refused_by_rules: ({ rules }) => rules.map(({ message }) => named(message)).join(" "),
  refusal_rule_exists: ({ name }) => `Ya hay una regla llamada «${name}». Elija otro nombre.`,
  unknown_refused_action: "Este tipo de ficha no tiene, o ya no tiene, esta acción.",
  unknown_refused_field: "Este tipo de ficha no tiene, o ya no tiene, este campo.",
  refusal_guard_missing: ({ name }) => `La regla «${named(name)}» utiliza un guard que no existe.`,
  relation_type_exists: ({ name }) => `Este módulo ya tiene un tipo de relación «${name}» entre estos objetos.`,
  relation_type_used: "Hay fichas relacionadas con este tipo, o las hubo. Archívelo en su lugar.",
  relation_objects_fixed: "Hay fichas relacionadas con este tipo, o las hubo: sus objetos ya no cambian.",
  relation_type_archived: "Este tipo de relación está archivado: ya no se añaden más.",
  several_relations: ({ count }) =>
    `Imposible: ${plural(count, "ficha tiene", "fichas tienen")} varias.`,
  relation_out_of_reach: ({ module }) =>
    `Este tipo de relación utiliza un objeto del módulo «${module}», que su módulo no ha marcado en «Necesita».`,
  relation_guard_missing: ({ name }) =>
    `El tipo de relación «${named(name)}» utiliza un guard que no existe.`,
  middle_not_own: "Solo un objeto de un módulo puede estar en medio.",
  nothing_in_the_middle: "Este tipo de relación no tiene objeto intermedio.",
  relation_off_guard: ({ guard }) => `Esta ficha no cumple «${named(guard)}».`,
  already_related: "Esta ficha ya tiene la única relación posible de este tipo.",
  other_already_related: "La otra ficha ya tiene la única relación posible de este tipo.",
  same_relation: "Estas dos fichas ya están relacionadas así.",
  related_to_itself: "Una ficha no se relaciona consigo misma.",
  related_record_archived: "Una de las dos fichas está archivada: la relación ya no cambia.",
  workflow_key_taken: ({ key, name }) =>
    `La clave «${key}» ya es la del workflow «${named(name)}» de este módulo.`,
  workflow_exists: ({ name }) => `Este módulo ya tiene un workflow «${name}».`,
  date_rule_changed: ({ by }) => `${by ?? "Alguien"} acaba de cambiar esta fecha. Recargue la página.`,
  unknown_date: "Este campo de fecha no existe, o ya no existe, para este tipo de ficha.",
  invalid_time: "Introduzca una hora, como 08:00.",
  no_address_there: "Ninguna cuenta está vinculada de esta forma a este tipo de ficha.",
  date_out_of_reach: ({ module }) =>
    `Este módulo no dice que necesita el módulo «${module}», que aporta estas fichas.`,
  unknown_event_field: "El evento no tiene este campo.",
  date_value_unsuited: "Esta información no es adecuada para este campo del evento.",
  unknown_timezone: "Esta zona horaria no existe.",
  workflow_changed: ({ by }) => `${by ?? "Alguien"} acaba de cambiar este workflow`,
  start_missing: "Añada al menos un inicio.",
  step_missing: "Añada al menos una etapa.",
  step_key_taken: ({ key }) => `La clave «${key}» ya es la de otra etapa.`,
  first_step: "El workflow empieza aquí: esta etapa no se puede eliminar.",
  unknown_line: ({ key }) =>
    `Nada tiene aquí la clave «${key}». Use una clave que se haya leído, o déjela vacía para añadir algo.`,
  trigger_missing: "Elija lo que lleva a esta etapa.",
  condition_missing: "Elija un guard: sin él, los casos siguientes nunca se probarían.",
  button_of_page: "Un botón ya no se configura en un workflow: coloque en la página un widget «Botón» que active el evento esperado.",
  no_such_step: "Elija la etapa a la que ir.",
  step_out_of_reach: ({ name }) => `Nunca se puede llegar a la etapa «${named(name)}».`,
  change_of_nothing: "Solo una modificación de la propia ficha puede precisar un campo.",
  same_value: "Elija otro valor: no cambiaría nada.",
  unknown_event: "Este evento no existe para este objeto. Elija otro.",
  asked_twice: "El botón ya pide este campo.",
  unknown_field: "Este objeto no tiene este campo. Quizá se haya eliminado.",
  workflow_out_of_reach: ({ module }) =>
    module === "base"
      ? "Este módulo no ha marcado el módulo de base en «Necesita»."
      : `Este módulo no ha marcado el de clave «${module}» en «Necesita».`,
  step_changed: ({ step }) =>
    step
      ? `La ficha ha cambiado de etapa mientras tanto. Ahora está en la etapa «${named(step)}».`
      : "La ficha ha cambiado de etapa mientras tanto. Aquí se ve por dónde va.",
  condition_unmet: ({ otherwise }) =>
    otherwise ? sentence(named(otherwise)) : "No se cumple ningún caso: la ficha se queda en su etapa.",
  record_not_counted: "Este workflow no espera ninguna ficha de este objeto.",
  records_to_settle: () => "Mire primero qué pasa con las fichas, y elija.",
  nothing_to_force: "La condición se cumple: no hay nada que forzar.",
  newer_version: ({ version }) => `Este workflow ha pasado a la versión ${version} mientras tanto. Compruebe la nueva etapa y vuelva a intentarlo.`,
  latest_version: "Esta ficha ya sigue la última versión.",
  followed_archived: "Esta ficha está archivada: ya no avanza. Restáurela primero.",
  action_key_taken: ({ key }) => `La clave «${key}» ya es la de otra acción.`,
  service_changed_since: ({ name }) => `«${named(name)}» ya no conviene a un servicio en Rust que llama: le falta un valor, o lee un resultado que el servicio ya no devuelve.`,
  made_after: ({ step, moment, rank }) => {
    const where = workflows.momentOf[moment](named(step));
    return `Este valor viene de la acción ${rank} ${where}, que se hace después de esta. Colóquela antes.`;
  },
  after_expiration: "La etapa vence antes: indique un plazo más corto o quite esta acción.",
  normal_after_expiration: "La etapa vence antes: indique una duración normal más corta.",
  never_late: "El workflow termina en esta etapa: ninguna ficha se retrasa ahí.",
  nothing_later: "Esta etapa termina el workflow: nada puede hacerse allí más tarde. Quite esta acción o añada algo que pueda ocurrir en la etapa.",
  unknown_source: "Este valor viene de algo que no existe aquí. Elija otro.",
  unsuited_source: "Este origen no es adecuado para este campo.",
  unsuited_look: "Esta presentación no va con esta información.",
  follows_several: ({ link, instead }) =>
    `«${named(link)}» puede llevar a varias fichas: no se sabría cuál seguir. ` +
    (instead.length > 0
      ? `Elija mejor ${enumeration(instead.map((one) => `«${named(one)}»`))}, que lleva a una sola.`
      : "Añada a este tipo de ficha un campo «Vínculo» hacia una sola ficha y elíjalo."),
  follows_another: "Este vínculo lleva a otro tipo de ficha que el que se debe seguir.",
  not_single: ({ name }) => `Dos fichas pueden tener el mismo valor en «${named(name)}»: no se sabría cuál hacer avanzar.`,
  unlike_fields: "Estos dos campos no son del mismo tipo.",
  no_fixed_record: "Un ajuste nunca designa una ficha ni una persona concreta. Elija de dónde viene.",
  nobody_there:
    "Este campo recibe a la persona que hace el paso. Nadie lo ha hecho, y este campo es obligatorio.",
  nobody_free: "No hay nadie libre en el equipo, y este campo es obligatorio.",
  too_many_days: ({ max }) => `${number(max)} días como máximo.`,
  action_failed: (details) =>
    actionFailed(details, {
      passage: (step) => `No se ha podido pasar a «${step}».`,
      notMade: (object, name) =>
        name ? `La ficha «${name}» (${object}) no se ha creado.` : `La ficha (${object}) no se ha creado.`,
      failed: (rank, service) => `La acción ${rank}, «${service}», ha fallado.`,
      field: (field, why) => `Campo «${field}»: ${why}`,
      nothingKept: "No se ha guardado nada.",
    }),
  webhook_name_taken: "Ya hay un servicio webhook con este nombre.",
  contract_address: "Escriba una dirección web completa, que empiece por https://, sin contraseña.",
  contract_not_public: "Esta dirección no lleva a un sitio público.",
  contract_silent: "El sitio no responde en esta dirección, o demasiado despacio.",
  contract_refused: ({ status }) =>
    status === 404 ? "No hay nada en esta dirección." : `El sitio se niega a dar el contrato (código ${status}).`,
  contract_too_large: ({ max }) => `Este contrato es demasiado grande: ${number(max / 1_048_576)} MB como máximo.`,
  contract_unreadable: ({ line, column }) =>
    line === null
      ? "Este contrato es ilegible: no es ni JSON ni YAML."
      : `Este contrato es ilegible: error en la línea ${number(line)}${column === null ? "" : `, columna ${number(column)}`}.`,
  contract_too_complex: "Este contrato es demasiado complejo para leerlo.",
  contract_version: ({ found }) =>
    found === null
      ? "Esto no es un contrato OpenAPI. Hace falta un contrato OpenAPI 3.1."
      : `Este contrato está en versión ${found}. Hace falta un contrato OpenAPI 3.1.`,
  contract_without_webhook: "Este contrato no describe ningún webhook.",
  calls_version: ({ found }) =>
    found === null
      ? "Esto no es un contrato OpenAPI. Hace falta un contrato OpenAPI 3.0 o 3.1."
      : `Este contrato está en versión ${found}. Hace falta un contrato OpenAPI 3.0 o 3.1.`,
  contract_without_method: "Este no es un contrato OpenAPI utilizable: no describe ningún método que llamar.",
  contract_without_site: "Este contrato no nombra ningún sitio que el CRM pueda llamar. Hace falta una dirección completa, en https.",
  script_object_unknown: ({ object }) => `El script lee una ficha del objeto «${object}», que no existe.`,
  script_object_out_of_reach: ({ object, module }) =>
    `El script lee una ficha del objeto «${object}», pero este módulo no ha marcado ${module === "base" ? "el módulo de base" : `el de clave «${module}»`} en «Necesita».`,
  category_exists: ({ name }) => `Ya hay una categoría llamada «${name}».`,
  unknown_category: "Esta categoría ya no existe. Elija otra.",
  external_contract_name_taken: "Ya hay un contrato con este nombre en este módulo.",
  external_contract_changed: "Alguien ha guardado este contrato mientras tanto.",
  site_unknown: "Elija uno de los sitios del contrato.",
  site_to_choose: ({ sites }) => `Indique a cuál de estos sitios llamar: ${sites.join(", ")}.`,
  contract_part_missing: ({ part }) => `Este contrato remite a una parte que no se encuentra: ${part}.`,
  contract_too_scattered: ({ max }) => `Este contrato remite a demasiados archivos: ${number(max)} como máximo.`,
  unknown_contract: "Este contrato ya no está en «Contratos entrantes».",
  unknown_method: ({ name }) => `El contrato no tiene ningún método «${name}».`,
  identifier_script: ({ method, line, column }) =>
    `El identificador de ${method} tiene una expresión incorrecta${line === null ? "" : `: error en la línea ${number(line)}${column === null ? "" : `, columna ${number(column)}`}`}.`,
  identifier_changes: ({ method }) =>
    `El identificador de ${method} cambiaría con cada mensaje: lee la hora, un valor aleatorio o un campo propio de cada mensaje.`,
  unknown_model: "Una marca RGPD está en una propiedad que el contrato no tiene.",
  contract_not_read: "Lea primero el contrato de esta dirección.",
  contract_name_taken: "Ya hay un contrato con este nombre en «Contratos entrantes».",
  contract_used: ({ used_by }) => `Este contrato lo utiliza ${uses(used_by)}.`,
  webhook_method_used: ({ method, used_by }) => `El método ${method} lo usa ${uses(used_by)}. Quítelo primero de ahí.`,
  transaction_exists: ({ module }) => `Este método ya tiene una transacción${module ? `, en el módulo «${named(module)}»` : ""}.`,
  transaction_changed: ({ by }) => `${by ?? "Alguien"} acaba de cambiar esta transacción. Recargue la página.`,
  transaction_method: "Ningún servicio expone este método.",
  transaction_without_step: "Añada al menos una etapa.",
  transaction_too_long: ({ max }) => `Demasiadas etapas: ${number(max)} como máximo.`,
  transaction_table: "Elija una tabla de este módulo.",
  transaction_parent: ({ object }) => `Antes hace falta una etapa que guarde la ficha «${named(object)}».`,
  transaction_message: "Este texto no es un mensaje: debe ser un objeto JSON, entre llaves.",
  transaction_message_too_large: ({ max }) => `Este mensaje es demasiado grande: ${number(max / 1_048_576)} MB como máximo.`,
  transaction_message_other: ({ method }) => `Este mensaje es de otro método: «${method}».`,
  transaction_missing: "Solo pueden faltar las líneas de una tabla vinculada: elija una tabla vinculada, o consérvelas.",
  transaction_key: "Este campo no puede servir de clave. Elija un campo de valor único que aún exista.",
  transaction_script: ({ line, column }) => `Script incorrecto${line === null ? "" : `: error en la línea ${number(line)}${column === null ? "" : `, columna ${number(column)}`}`}.`,
  transaction_reads: ({ name }) => `El script lee «${name}», que no existe aquí. Puede leer event y las etapas anteriores.`,
  webhook_service_used: ({ used_by }) => `Este servicio lo utiliza ${uses(used_by)}. Quítelo antes de ahí.`,
  webhook_versions_full: ({ max }) => `Un servicio tiene ${number(max)} versiones como máximo. Elimine primero la más antigua.`,
  webhook_last_version: "Es la única versión de este servicio. Elimine más bien el servicio.",
  webhook_sender_missing: ({ methods }) => `La clave de la transacción de estos métodos no dice quién envía: ${list(methods)}. Indique si se debe añadir el remitente.`,
  webhook_same_contract: "Este contrato es el mismo que el de la versión actual.",
  transactions_to_review: ({ transactions }) => `Transacciones por revisar antes de terminar: ${uses(transactions)}.`,
  webhook_service_changed: "Alguien acaba de cambiar este servicio. Recargue la página.",
  sender_format: ({ max }) =>
    `Esta clave puede tener letras minúsculas sin acento, cifras y guiones: ${number(max)} caracteres como máximo.`,
  sender_taken: "Otro servicio tiene este remitente, o lo tuvo. Elija otro.",
  retention_days: ({ min, max }) => `Entre ${number(min)} y ${number(max)} días. Un mensaje nunca se conserva para siempre.`,
  retention_too_long: ({ max }) => `${plural(max, "día", "días")} como máximo: es el límite de la empresa.`,
  retention_too_long_for: ({ service, max }) => `El servicio ${service} conserva sus mensajes más tiempo que el límite de la empresa, ${plural(max, "día", "días")}.`,
  retention_confirm: ({ messages: { count } }) => `Este cambio afecta a ${plural(count, "mensaje ya recibido", "mensajes ya recibidos")}.`,
  retention_above: ({ services }) => `Estos servicios conservan sus mensajes más tiempo: ${services.map(({ name }) => name).join(", ")}.`,
  header_format: "No es un nombre de encabezado: letras, cifras y guiones, sin espacios.",
  secret_too_short: ({ min }) => `Demasiado corto: ${number(min)} caracteres como mínimo.`,
  only_in_automations: "Solo un automatismo puede esperar. En un workflow, use el plazo de una flecha.",
  unknown_automation: "Este automatismo ya no existe. Elija otro.",
  automation_loop: ({ automation, with: others }) =>
    others.length > 0
      ? `El automatismo «${named(automation)}» y ${enumeration(others.map((one) => `«${named(one)}»`))} se vuelven a lanzar entre sí sin fin: se ha detenido antes de volver a empezar. Añada una condición al inicio de uno de ellos.`
      : `El automatismo «${named(automation)}» se vuelve a lanzar a sí mismo sin fin: se ha detenido antes de volver a empezar. Añada una condición a su inicio.`,
  box_failed: ({ service, on, why }) =>
    [
      `«${named(service)}» ha fallado.`,
      on ? `Campo «${named(on)}»: ${why}` : why,
      "No hay nada previsto en ese caso: el automatismo se ha detenido ahí.",
    ].join(" "),
  service_result_unknown: "El CRM se detuvo o no obtuvo respuesta durante la llamada: no se sabe si el servicio actuó. Compruébelo con el servicio.",
  run_ended: "Este automatismo ya no está en curso.",
  several_records: "Varias fichas coinciden. No se ha escrito nada.",
  run_archived: "La ficha está archivada: el automatismo se ha detenido.",
  workflow_loop: ({ to, with: others = [] }) =>
    others.length > 0
      ? `Este workflow y ${enumeration(others.map((one) => `«${named(one)}»`))} se vuelven a iniciar entre sí sin fin: se ha detenido antes de volver a la etapa «${named(to)}». Añada una condición al inicio o a las acciones de uno de ellos.`
      : `El workflow se vuelve a iniciar a sí mismo sin fin: se ha detenido antes de volver a la etapa «${named(to)}». Añada una condición a su inicio o a sus acciones.`,

  preset_exists: ({ name }) => `El preset «${name}» ya existe para este objeto.`,
  unknown_preset_object: "Este objeto no puede tener presets.",
  unknown_preset: "Este preset ya no existe. Vuelva a cargar la página.",
  unsuited_preset_source: "Esta fuente no es adecuada para este campo.",
  several_default_presets: "Un solo preset por defecto para cada objeto.",

  // The public forms.
  public_form_changed: ({ by }) => `${by ?? "Alguien"} ha modificado este formulario mientras tanto. Recargue la página.`,
  public_form_key_taken: ({ key }) => `Otro formulario ya tiene la clave «${key}». Cambie su nombre en inglés.`,
  records_out_of_reach: () => "Este módulo no indica que necesita el de estas fichas.",
  field_not_asked: "Este campo no existe o no se puede pedir a un visitante.",
  field_repeated: "Este campo ya se pide o ya se rellena automáticamente.",
  nothing_asked: "Un formulario hace al menos una pregunta.",
  unknown_duplicate_rule: "Estas fichas no tienen esta regla de duplicado exacta.",
  site_format: "Se espera la dirección de un sitio, sin página: https://www.example.com",
  page_format: "Se espera la dirección de una página: https://www.example.com/gracias",
};
