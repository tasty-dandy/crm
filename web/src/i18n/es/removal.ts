import type { Texts } from "../index.ts";

const removal: Texts["removal"] = {
  quoted: (name) => `«${name}»`,
  goesWith: "Lo que se va con él",
  alone: "Nada más se va con él.",
  changes: "Lo que cambia en otros lugares",
  later:
    "La producción todavía no cambia. Si contiene fichas, elegirá archivarlas o eliminarlas definitivamente al aplicarlo.",
  archives: "Archivados",
  notice: "Archivado. Sus datos se conservan en producción.",
  noticeHere: "Archivado. Sus datos se conservan.",
  lookOnly: "Puede ver lo que contiene. Nada se modifica mientras esté archivado.",
  archiving: "Archivado",
  on: "El",
  by: "Por",
  kept: "Datos conservados",
  restore: "Restablecer",
  erase: "Eliminar definitivamente",
  openFirst: "Para restablecerlo, empiece a modificar los ajustes de este entorno.",
  elsewhere: "Un módulo se restablece en un entorno de prueba, y después se aplica en producción.",
  withModule: "El módulo está archivado: restablézcalo primero.",
  restoring: (name) => `¿Restablecer «${name}»?`,
  comeBack: (names) => `Esto vuelve a este entorno, sin ninguna ficha: ${names}.`,
  inProduction: (held) => `La producción recuperará ${held} cuando lo aplique.`,
  needsToo: (name, needed) =>
    `«${name}» necesita ${needed}, también archivado. Todo se restablecerá a la vez.`,
  restoreAll: (count) => (count === 2 ? "Restablecer los dos" : "Restablecer todo"),
  restored: {
    module: "El módulo se ha restablecido.",
    object: "El objeto se ha restablecido.",
    table: "La tabla se ha restablecido.",
  },
  erasing: (name) => `¿Eliminar «${name}» definitivamente?`,
  erasingHelp: (held) =>
    `Cuando lo aplique, la producción perderá ${held}. Se hace una copia de seguridad justo antes. La clave vuelve a estar libre.`,
  erasingEmpty: "La clave vuelve a estar libre.",
  seeModule: "Ver el módulo archivado",
  seeObject: "Ver el objeto archivado",
  rowsOf: (table) => `1 fila de «${table}»`,
  contains: (held) => `La producción contiene ${held}: ¿qué hacer?`,
  archiveHelp: "Desaparece de las pantallas. Los datos se quedan y pueden volver.",
  eraseHelp: "Los datos se borran. Se hace una copia de seguridad justo antes.",
  neverErased: "Algunas fichas tienen información en ella: se conserva. Solo puede archivarla.",
  alreadyArchived:
    "Ya está archivado. Para conservarlo, restablézcalo en el entorno de prueba o abandone este cambio.",
  comesBack: (held) =>
    `La producción recupera ${held}, con su historial. Los roles recuperan los derechos que tenían. Se hace una copia de seguridad justo antes.`,
};
export default removal;
