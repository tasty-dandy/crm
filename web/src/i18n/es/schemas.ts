import type { Texts } from "../index.ts";

const schemas: Texts["schemas"] = {
  toEdit: "Para modificar las propiedades",
  types: {
    text: "Texto",
    number: "Número",
    date: "Fecha",
    boolean: "Sí o no",
    list: "Lista de valores",
    link: "Enlace a un objeto",
    file: "Archivo",
    object: "Grupo de campos",
  },
  format: "Formato",
  formats: {
    single_line: "Una línea",
    multiline: "Varias líneas",
    mermaid: "Diagrama Mermaid",
  },
  formatHelp: {
    single_line: "Un campo de una sola línea.",
    multiline: "Un campo grande, a todo el ancho.",
    mermaid: "Se escribe el texto del diagrama y el diagrama aparece debajo, a todo el ancho.",
  },
  diagram: "Diagrama",
  diagramOf: (name: string) => `Diagrama: ${name}`,
  diagramExample: "Ejemplo: flowchart LR y, en otra línea, A[Presupuesto] --> B[Pedido]",
  /** `line`: where to look, if it is known. */
  notDrawn: (line: number | null): string =>
    line === null ? "No se puede dibujar este diagrama." : `No se puede dibujar este diagrama: compruebe la línea ${line}.`,
  keptAnyway: "El texto se guardará tal cual.",

  groupDeletedToo: "También se eliminarán los campos de este grupo.",

  example: "Ejemplo: Facturación",
  typeHelp: "El tipo puede cambiar mientras ninguna ficha tenga un valor en este campo.",
  typeInUse: "Hay fichas que ya tienen un valor en este campo: su tipo ya no puede cambiar.",
  groupExample:
    "Ejemplo: sedes, con una ciudad y una superficie. Elegirá sus campos a continuación.",
  repeatable: "Repetible en una ficha",
  several: "Varios valores posibles",
  personal: "Dato personal (RGPD)",
  personalHelp:
    "Permite reconocer a alguien. En la ficha de un contacto, el valor se vacía cuando se anonimiza a la persona.",
  personalGroup: "Sí, como el grupo que contiene este campo.",
  /** In a diagram. */
  personalShort: "RGPD",
  searchable: "Se encuentra en la búsqueda global",
  searchableHelp: "Lo que se escribe con Ctrl+K también se busca en este campo.",

  addTo: (name) => `Añadir: ${name}`,
  addRow: "Añadir una línea",
  addValue: "Añadir un valor",
  emptyList: "Lista todavía vacía",

  /** Lists of types, such as those of the addresses. */
  deletedType: "Tipo eliminado",

  /** Fields that only tell the end of their values. */
  approvals: {
    title: "Por aprobar",
    waitingFor: (field: string) => `Cambio pendiente: ${field}`,
    newValue: (field: string) => `${field}: nuevo valor pendiente`,
    /** After the name of a person, before the value. */
    proposes: "propone",
    oldStays: "El valor anterior se sigue usando hasta la aprobación.",
    together: (fields: string) => `${fields} van juntos: la respuesta vale para todos.`,
    alone: "Usted es la única persona de la empresa: puede aprobar su propio cambio.",
    /** Before the names of roles, or what follows. */
    approvedBy: "Puede aprobarlo",
    administrator: "un administrador",
    nobody: "Nadie más tiene este rol: un administrador puede aprobar, o añadir un rol.",
    emptied: "vaciar este campo",
    aloneTitle: "¿Aprobar su propio cambio?",
    aloneHelp: "Nadie más puede hacerlo por ahora. El historial dirá que lo aprobó usted solo.",
    refuseTitle: "¿Rechazar este cambio?",
    reason: "Motivo",
    refuseHelp: (author: string) => `El valor anterior se conserva. ${author} ve el motivo.`,
    refused: (field: string, by: string | null, at: string | null) =>
      `Cambio rechazado: ${field}${by ? `, por ${by}` : ""}${at ? `, ${at}` : ""}.`,
    alreadyAsked: "Un nuevo valor ya espera una aprobación.",
    nothing: "Nada por aprobar",
    nothingHelp: "Los cambios que deba aprobar aparecerán aquí.",
    record: "Ficha",
    change: "Cambio",
    askedBy: "Solicitado por",
    /** In the history of a record, after the name of a person. */
    history: {
      created: (field: string) => `solicitó un cambio por aprobar: ${field}`,
      accepted: (field: string) => `aceptó el cambio: ${field}`,
      refused: (field: string) => `rechazó el cambio: ${field}`,
      withdrawn: (field: string) => `retiró su solicitud de cambio: ${field}`,
      cancelled: (field: string) => `anuló la solicitud de cambio: ${field}`,
      alone: "Aprobado por su autor, único usuario de la empresa.",
    },
  },
  files: {
    none: "Ninguno",
    count: (count) => `${count} archivos`,
    notCopied: "Archivo no copiado",
    erased: "Borrado",
    erasedNamed: (name) => `${name} (borrado)`,
    sent: (size, by, day) => `${size} · ${by}, ${day}`,
    open: (name) => `Abrir ${name}`,
    download: "Descargar",
    downloadThis: (name) => `Descargar ${name}`,
    add: "Añadir un archivo",
    addImage: "Soltar una imagen",
    replace: "Sustituir el archivo",
    replaceImage: "Sustituir la imagen",
    largest: (size) => `${size} como máximo por archivo.`,
    order: "La primera es la imagen de la ficha. Se ordenan arrastrándolas.",
    earlier: (name) => `Adelantar ${name}`,
    later: (name) => `Atrasar ${name}`,
    sending: (name) => `Envío de ${name}`,
    stop: "Detener",
    stopThis: (name) => `Detener el envío de ${name}`,
    close: (name) => `Descartar ${name}`,
    wait: "Todavía se está enviando un archivo.",
    removed: "Retirados hace menos de 30 días",
    putBack: "Restablecer",
    putBackThis: (name) => `Restablecer ${name}`,
  },

  masked: {
    hide: "Ocultar",
    copy: "Copiar",
    copied: "Copiado.",
    /** In the history of a record, after the name of a person. */
    shown: (field: string) => `mostró el campo «${field}»`,
    given: (field: string, service: string) => `dio el campo «${field}» a «${service}»`,
    another: (field: string) => `Nuevo valor de «${field}»`,
    kept: (now: string) => `Actualmente: ${now}. Se conserva si no escribe nada.`,
    clear: "Vaciar",
    cleared: "El valor se borrará al guardar.",
    keep: "Conservar el valor actual",
    unmask: "Todos verán estos valores",
    unmaskHelp: "Los valores de este campo dejarán de estar ocultos: todas las personas que ven la ficha los verán enteros, historial incluido.",
    unmaskAnyway: "Dejar de ocultar",
  },

  /** The fields that lead to members or to teams. */
  people: {
    member: "Miembro de la empresa",
    team: "Equipo",
    add: "Añadir a alguien",
    addTeam: "Añadir un equipo",
    search: "Buscar un nombre",
    noMatch: "Ningún nombre coincide.",
    only: (team) => `Solo las personas del equipo «${team}».`,
    notSeen: "Estar elegido aquí no da acceso a la ficha.",
    /** In the filter of a list. */
    me: "yo",
    myTeam: "mi equipo",
  },
};
export default schemas;
