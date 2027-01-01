/** What other programs send to the company: who they are, their contracts, and what is about people. */
import { number, plural } from "../words.ts";

export default {
  title: "Servicios webhook",
  intro: "Un servicio webhook recibe los datos de otro programa y los da a sus módulos.",
  none: "Ningún servicio",
  add: "Añadir un servicio",
  exposes: (count: number) =>
    count === 0 ? "Ningún método expuesto" : plural(count, "método expuesto", "métodos expuestos"),

  name: "Nombre del servicio",
  example: "Ejemplo: Tienda en línea",
  from: "Dónde está el contrato",
  address: "Dirección externa",
  space: "Contratos entrantes",
  spaceHelp: "Los contratos que deposite aquí pueden servir a varios servicios.",
  contractAddress: "Dirección del contrato",
  read: "Leer el contrato",
  reading: "Leyendo…",
  contract: "Contrato",
  choose: "Elija un contrato",
  chooseFirst: "Elija primero un contrato.",
  emptySpace: "Ningún contrato por ahora. Deposite uno.",
  deposit: "Depositar un contrato",
  depositHelp: "Un archivo JSON o YAML, guardado al momento.",
  nothingSaved: "No se ha guardado nada.",
  usedBy: (services: string) => `Utilizado por ${services}`,
  unused: "Ningún servicio lo utiliza",
  deleteContract: "Eliminar el contrato",

  here: "Dirección de este entorno",
  inProduction: "Está en producción. Un entorno de prueba tiene su propia dirección y su propio secreto.",
  inCopy: "Está en un entorno de prueba. La producción tiene su propia dirección y su propio secreto.",
  receivingAddress: "Dirección de recepción",
  secrets: { hmac: "Secreto", api_key: "Clave de API" },
  savedOn: {
    hmac: (day: string) => `Guardado: ${day}`,
    api_key: (day: string) => `Guardada: ${day}`,
  },
  noSecret: { hmac: "Ningún secreto guardado", api_key: "Ninguna clave guardada" },
  replace: "Sustituir",
  refusedWithoutSecret: "Todos los mensajes se rechazan mientras no haya nada guardado aquí.",
  secretForOther:
    "La prueba de identidad ha cambiado: lo que estaba guardado ya no sirve. Mientras tanto, todos los mensajes se rechazan.",
  giving: { hmac: "Guardar el secreto", api_key: "Guardar la clave de API" },
  replacing: { hmac: "Sustituir el secreto", api_key: "Sustituir la clave de API" },
  replaces: "El anterior deja de funcionar al momento. El remitente sigue siendo el mismo.",
  secretHelp: "El mismo que tiene el remitente. No se volverá a mostrar nunca.",
  refusedToday: (count: number, time: string) =>
    `${plural(count, "mensaje rechazado", "mensajes rechazados")} hoy, el último a las ${time}`,
  refusedLately: (count: number, when: string) =>
    `${plural(count, "mensaje rechazado", "mensajes rechazados")} en los últimos 30 días. El último: ${when}`,
  refusedBecause: (told: string, why: string | null) =>
    why ? `${told}. Motivo del último rechazo: ${why}` : `${told}.`,
  refusals: {
    proof: "firma o clave errónea o ausente. Compruebe estos ajustes.",
    time: "marca de tiempo ausente, o a más de 5 minutos de la hora del CRM.",
    no_secret: "no había nada guardado para comprobar al remitente.",
    unreadable: "el mensaje no es un objeto JSON legible.",
    too_large: "el mensaje supera 1 MB.",
    not_exposed: "el método no está expuesto.",
    too_many: "demasiados mensajes en el mismo minuto.",
  },

  reception: "Recepción",
  sender: "Remitente",
  senderOfName: "Se escribe en cada mensaje recibido. Si se deja vacío, se forma con el nombre del servicio.",
  senderHelp: "Se escribe en cada mensaje recibido. Los ya recibidos conservan el anterior.",
  contractKey: "Identificador del contrato",
  contractKeyHelp: "Se escribe en cada mensaje recibido. No cambia nunca.",
  methodIn: "Método leído en",
  methodSources: { field: "Un campo del mensaje", header: "Un encabezado" },
  methodField: "Nombre del campo",
  methodHeader: "Nombre del encabezado",
  identity: "Prueba de identidad",
  proofs: { hmac: "Firma HMAC", api_key: "Clave de API" },
  hmacHelp: "Cada mensaje se firma con un secreto que nunca se envía.",
  apiKeyHelp: "Menos segura que una firma: la clave viaja en cada mensaje.",
  algorithm: "Algoritmo",
  weak: (name: string) => `${name} (débil)`,
  weakHelp: "SHA-1 es un algoritmo débil. Consérvelo solo si el remitente no ofrece otro.",
  encoding: "Escritura de la firma",
  encodings: { hex: "Hexadecimal" },
  signatureHeader: "Encabezado de la firma",
  prefix: "Prefijo",
  signed: "Lo que se firma",
  signedParts: { body: "Solo el cuerpo", timestamp_body: "La marca de tiempo y el cuerpo" },
  timestampHeader: "Encabezado de la marca de tiempo",
  separator: "Separador",
  margin: "Un mensaje firmado a más de 5 minutos de la hora del CRM se rechaza.",
  headerNotSigned:
    "La firma no protege los encabezados: quien intercepte un mensaje podría cambiar su método.",
  keyHeader: "Encabezado de la clave",

  methods: "Métodos que exponer",
  expose: (method: string) => `Exponer ${method}`,
  count: (exposed: number, all: number) =>
    `${number(exposed)} de ${number(all)} ${exposed === 1 ? "expuesto" : "expuestos"}`,
  lost: (names: string) => `Este contrato ya no tiene: ${names}. Estas elecciones se quitarán al guardar.`,
  reserved:
    "Este contrato describe campos cuyo nombre está reservado al CRM, que los añade él mismo a cada mensaje recibido:",

  structure: (method: string) => `Estructura de ${method}`,
  quoted: (text: string) => `«${text}»`,
  noBody: "El contrato no describe ningún dato JSON para este método.",
  onlyOne: (type: string) => `Este método envía un solo valor: ${type}.`,
  property: "Propiedad",
  model: (name: string) => `Modelo ${name}`,
  object: (path: string) => `Objeto ${path}`,
  message: "Mensaje",
  same: (model: string, many: boolean) => `como ${model}${many ? " (lista)" : ""}`,
  also: (models: string) => `También con las propiedades de ${models}, descritas en otra parte.`,
  choice: "Una de las formas posibles",
  required: "obligatorio",
  optional: "opcional",
  kinds: {
    text: "texto",
    number: "número",
    integer: "número entero",
    boolean: "sí o no",
    object: "objeto",
    list: "lista",
  },
  formats: {
    "date-time": "fecha y hora",
    date: "fecha",
    time: "hora",
    email: "correo electrónico",
    uri: "dirección web",
    url: "dirección web",
    uuid: "identificador",
  },
  wraps: { list: "lista", map: "por nombre" },
  or: " o ",
  orEmpty: ", puede estar vacío",
  unsaid: "tipo no indicado",

  personal: "RGPD",
  isPersonal: (what: string) => `RGPD: ${what}`,
  whole: "Todo este modelo se trata como personal. Indique mejor las propiedades afectadas.",
  shared: (model: string, methods: string) =>
    `El modelo ${model} sirve también para ${methods}: sus marcas se aplican allí también.`,
  clearing: (model: string) => `¿Quitar la marca RGPD: ${model}?`,
  clears: (count: number) =>
    count === 1 ? "Esta propiedad tampoco estará ya marcada:" : "Estas propiedades tampoco estarán ya marcadas:",
  clear: "Quitar las marcas",

  /** What a message is about. */
  identifier: {
    title: (method: string) => `Identificador de ${method}`,
    help: "Dice de qué trata un mensaje, por ejemplo de qué pedido. Dos mensajes sobre el mismo pedido tienen el mismo identificador.",
    way: "De dónde viene el identificador",
    ways: { none: "Ningún identificador", fields: "Uno o varios campos", expression: "Una expresión JSLT" },
    field: "Campo",
    addField: "Añadir otro campo",
    choose: "Elija un campo",
    joined: "Los campos se unen en este orden, separados por «/».",
    gone: "El contrato no tiene este campo.",
    noField: "El contrato no describe ningún campo adecuado. Escriba mejor una expresión.",
    missingField: "Elija al menos un campo.",
    expression: "Expresión",
    expressionHelp: "Lee el mensaje recibido: $.numero para un campo, [$.boutique, $.numero] para unir dos.",
    missingExpression: "Escriba una expresión.",
    wrongAt: ({ line, column }: { line: number | null; column: number | null }) =>
      line === null
        ? "Esta expresión no puede funcionar."
        : `Error en la línea ${number(line)}${column === null ? "" : `, columna ${number(column)}`}.`,
    shorten: "Acortar el identificador",
    shortenHelp: "Siempre tendrá 16 caracteres. El original se guarda al lado.",
    personal:
      "Este identificador lleva la marca RGPD: se calcula con un dato personal. Incluso acortado, sigue designando a la misma persona.",
    try: "Probar con el último mensaje recibido",
    trying: "Probando…",
    obtained: "Identificador obtenido",
    original: "Original",
    noMessage: "Todavía no se guarda aquí ningún mensaje de este método.",
    changing: "¿Cambiar el identificador?",
    changes: (methods: string) => `Ya se han recibido mensajes para ${methods}.`,
    mayChange: (methods: string) => `Es posible que la producción ya haya recibido mensajes para ${methods}.`,
    consequence:
      "Los próximos mensajes tendrán otro identificador: las fichas nuevas ya no encontrarán las antiguas. Los mensajes ya recibidos conservan el suyo.",
    saveAnyway: "Guardar de todos modos",
  },

  versions: {
    one: "Versión del contrato",
    two: "Dos versiones del contrato",
    version: "Versión",
    state: "Estado",
    last: "Último mensaje en producción",
    transactions: "Transacciones",
    see: (version: string) => `Ver ${version}`,
    shown: "(se muestra abajo)",
    given: (version: string) => `Contrato ${version}`,
    accepted: "Aceptada",
    prepared: "En preparación",
    noMessage: "Ninguno",
    noTransaction: "Ninguna",
    states: {
      ready: (count: number) => plural(count, "lista", "listas"),
      review: (count: number) => `${number(count)} por revisar`,
      check: (count: number) => `${number(count)} por verificar`,
    },
    saveFirst: "Guarde primero lo que ha cambiado en esta página.",
    contractOf: (version: string) => `Contrato de ${version}`,

    changes: (version: string) => `Lo que cambia con ${version}`,
    changesFrom: (version: string) => `Lo que cambia respecto a ${version}`,
    looks: { removed: "Retirado", added: "Añadido", changed: "Modificado" },
    method: "Método",
    whole: "Todo el mensaje",
    becomes: (before: string, after: string) => `era: ${before}, pasa a ser: ${after}`,
    otherType: "cambia de tipo",
    nowOptional: "pasa a ser opcional",
    nowRequired: "pasa a ser obligatorio",
    more: "Hay otros cambios que no se muestran.",
    toReview: (fields: string) => `la transacción lee ${fields}. Hay que revisarla.`,
    toCheck: "hay que verificar la transacción. El CRM no puede saber todo lo que lee.",
    renamed: (former: string, next: string) =>
      `Un método retirado puede tener otro nombre en ${next}. Puede copiar allí su configuración de ${former}.`,
    copyOf: (method: string) => `Copiar la configuración de ${method}`,
    copyHelp: "Se copian su identificador y su transacción, y el método elegido queda expuesto.",
    copyTo: (version: string) => `Método de ${version}`,
    chooseMethod: "Elija un método",
    nowhere: (version: string) => `Todos los métodos de ${version} ya tienen una transacción.`,

    addHelp: (version: string) =>
      `Se copia lo que ha configurado para ${version}. Después, cada versión tiene su propia configuración.`,
    same: (version: string) => `Este contrato es el mismo que el de ${version}. No hay nada que añadir.`,
    confirmAdd: "Añadir esta versión",

    removeThis: (version: string) => `Eliminar ${version}`,
    onlyOther: (version: string) =>
      `Cuando estos cambios se apliquen en producción, solo se aceptarán los mensajes de ${version}.`,
    lastOf: (version: string, when: string) => `Último mensaje de ${version} en producción: ${when}.`,
    neverOf: (version: string) => `No ha llegado ningún mensaje de ${version} en producción.`,
    noError: "Ningún mensaje con error.",
    errors: (count: number) =>
      count === 1
        ? "1 mensaje sigue con error: ya no se podrá volver a procesar."
        : `${number(count)} mensajes siguen con error: ya no se podrán volver a procesar.`,
    takesAway: (version: string) =>
      `Las transacciones de ${version} se eliminan con ella. Sus mensajes y sus fichas se conservan.`,

    recognise: "Reconocer la versión",
    where: "Dónde leer la versión",
    whereHelp:
      "El remitente puede escribir ahí v1 o v2, o la versión que el contrato se da. Si no, el CRM compara el mensaje con los contratos.",
    nowhereTold: "El mensaje no la dice",
    field: "Campo de la versión",
    header: "Cabecera de la versión",
    unknown: "Si la versión es desconocida",
    unknownHelp: "Cuando el mensaje respeta los dos contratos y nada permite distinguirlos.",
    policies: {
      error: "Poner en error",
      oldest: "Tratar como la más antigua",
      newest: "Tratar como la más reciente",
    },
  },

  /** How long the messages are kept as they came. */
  retention: {
    title: "Duración de conservación de los mensajes",
    after: "Después de este número de días",
    what: "Qué se hace",
    actions: { anonymise: "Anonimizar los campos «RGPD»", erase: "Borrar el mensaje" },
    help: {
      anonymise: "Los campos que el contrato no describe también se vacían. Las fichas creadas por estos mensajes no cambian.",
      erase: "El diario conserva el servicio, el método, la fecha y el resultado. Las fichas creadas por estos mensajes no cambian.",
    },
    atMost: (days: number) => `${plural(days, "día", "días")} como máximo: es el límite de la empresa.`,
    days: (days: number) => plural(days, "día", "días"),

    maximum: "Duración máxima de conservación de los mensajes, en días",
    maximumHelp: "Ningún servicio puede conservar sus mensajes más tiempo. Si se deja vacío, no hay límite.",
    saved: "Guardado.",
    above: "¿Reducir la duración de estos servicios?",
    aboveHelp: (max: string) => `Conservan sus mensajes más tiempo. Su duración pasa a ${max}:`,
    aboveOne: (service: string, days: string) => `${service}: ${days} actualmente`,
    later: "El número de mensajes afectados se dará al aplicar estos cambios en producción.",
    reduce: "Reducir su duración",

    confirm: "¿Cambiar también los mensajes ya recibidos?",
    touched: (count: number) =>
      `${plural(count, "mensaje ya recibido está afectado", "mensajes ya recibidos están afectados")}: se vuelve a calcular lo que es RGPD y la fecha prevista.`,
    atOnce: (count: number) =>
      `${plural(count, "mensaje se anonimizará o se borrará", "mensajes se anonimizarán o se borrarán")} de inmediato. No se podrá deshacer.`,
    save: "Guardar y recalcular",
    received: "Mensajes ya recibidos",

    fresh: "Nueva, por revisar",
    freshHelp: (version: string) => `Algunas propiedades no estaban en ${version}. Indique si son RGPD.`,
    freshMethod: (version: string) => `Este método no estaba en ${version}. Revise todas sus propiedades e indique cuáles son RGPD.`,
  },

  askDeletion: "Eliminar el servicio…",
  delete: "Eliminar el servicio",
  deletes:
    "Sus ajustes, su dirección y su secreto se eliminarán con él, en este entorno. Sus mensajes se rechazarán; los ya recibidos siguen en el registro. No se podrá deshacer.",
};
