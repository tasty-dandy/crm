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

  askDeletion: "Eliminar el servicio…",
  delete: "Eliminar el servicio",
  deletes: "Sus métodos expuestos y sus marcas RGPD se eliminarán con él. No se podrá deshacer.",
};
