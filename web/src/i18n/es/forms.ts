/** The forms that a tenant writes in a module, in TypeScript. */
import type { Texts } from "../index.ts";
import { enumeration, number } from "../words.ts";

const forms: Texts["forms"] = {
  itsForms: "Sus formas, con código",
  none: "Ninguna forma.",
  create: "Nueva forma",
  kind: (module) =>
    `Forma del módulo «${module}»`,
  toEdit: "Para escribir formas",
  intro: "Una forma dibuja un widget con su propio código, en un marco aparte.",
  code: (name) =>
    `Código de ${name}`,
  files: "Archivos",
  drop: "Añadir un archivo",
  dropHelp: "Un archivo .ts, .js o .mjs escrito en otro lugar. Una biblioteca se pone al lado: nada viene de internet.",
  notCode: (names) =>
    `No es un archivo .ts, .js ni .mjs: ${names}.`,
  replace: (name) =>
    `¿Sustituir el código de «${name}»?`,
  replaceHelp: "Ya hay código. Si se sustituye, lo que no está guardado se pierde.",
  replaceConfirm: "Sustituir el código",
  beside: (name) =>
    `Añadir «${name}» al lado`,
  besideHelp: (name) =>
    `Al lado, el código lo usa con import … from "./${name}".`,
  line: (line, text) =>
    `Línea ${number(line)}: ${text}`,
  preview: "Vista previa con datos reales del entorno de prueba",
  previewObject: "Fichas mostradas",
  toFill: "Un espacio obligatorio no tiene nada que mostrar con este objeto: elija otro.",
  changeCode:
    "Cambiar el código es hacer una nueva versión del módulo, en un entorno de prueba.",
  places: "Sus espacios",
  place: (name) =>
    `Espacio «${name}»`,
  newPlace: "Nuevo espacio",
  addPlace: "Añadir un espacio",
  placeKey: "Nombre en el código",
  placeType: "Recibe",
  types: {
    text: "Texto",
    number: "Número",
    date: "Fecha",
    boolean: "Sí o no",
  },
  required: "Obligatorio",
  removePlace: "Quitar este espacio",
  rights: "Lo que puede hacer",
  rightNames: {
    open: "Abrir una ficha",
    create: "Crear una ficha",
    position: "Leer la ubicación del dispositivo",
  },
  never: "Siempre prohibido: ir a internet, leer el resto de la página, usar su conexión.",
  submit: "Crear la forma",
  created: "La forma se ha creado. Está en la lista «Forma» de los widgets.",
  saved: "Cambios guardados.",
  toFix: "Corrija lo que está en rojo.",
  delete: "Eliminar la forma",
  unused: "Ningún widget la usa.",
  concerned: "Hay widgets afectados",
  concernedHelp: "Lo que mostraban en un espacio quitado o cambiado desaparece. Un nuevo espacio obligatorio queda por rellenar.",
  saveAnyway: "Guardar de todos modos",
  changedBy: (name) =>
    `${name ?? "Alguien"} acaba de cambiar esta forma`,
  stuck: "Este widget ya no responde.",
  failed: "Este widget ha encontrado un error.",
  unknownPlace: (place, places) =>
    `El espacio «${place}» no existe. ${places.length > 1 ? "Los espacios son" : "El espacio es"} ${enumeration(places.map((one) => `«${one}»`))}.`,
  drawsNothing: "El código no da ningún dibujo a «widget».",
  refused: (action) =>
    `Acción rechazada: ${action}. Márquela en «Lo que puede hacer» si la forma la necesita.`,
  allowed: (action) =>
    `Acción autorizada: ${action}. La vista previa no sale de esta página.`,
  noPosition: "La ubicación del dispositivo no está disponible.",
  contains: (module) =>
    `El módulo «${module}» contiene código.`,
  containsHelp: "Solo funcionará en producción si usted lo acepta, y mientras nadie lo cambie.",
  can: "Puede:",
  canNothing: "Solo muestra sus datos.",
  seeCode: "Ver el código",
  seeChanges: "Ver lo que cambia",
  hideCode: "Ocultar el código",
  asksMore: (actions) =>
    `Nuevo: también pide ${actions}.`,
  accept: "Acepto este código y lo que puede hacer",
  toAccept: "Acepte cada código antes de pasarlo a producción.",
  unchangedLines: (count) =>
    `${count} líneas sin cambios`,
  removed: (name) =>
    `Archivo quitado: ${name}`,
};

export default forms;
