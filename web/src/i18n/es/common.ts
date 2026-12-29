import type { Texts } from "../index.ts";

const common: Texts["common"] = {
  colon: ": ",
  optional: "(opcional)",
  name: "Nombre",
  type: "Tipo",
  required: "Obligatorio",
  yes: "Sí",
  no: "No",
  notFilled: "Sin rellenar",
  administrator: "Administrador",
  member: "Miembro",

  save: "Guardar",
  cancel: "Cancelar",
  close: "Cerrar",
  edit: "Modificar",
  change: "Cambiar",
  delete: "Eliminar",
  remove: "Quitar",
  add: "Añadir",
  archive: "Archivar",
  restore: "Restaurar",
  retry: "Reintentar",

  editThis: (name) => `Modificar ${name}`,
  deleteThis: (name) => `Eliminar ${name}`,
  removeThis: (name) => `Quitar ${name}`,
  archiveThis: (name) => `Archivar ${name}`,
  restoreThis: (name) => `Restaurar ${name}`,
  moveUp: (name) => `Subir ${name}`,
  moveDown: (name) => `Bajar ${name}`,
  editing: (name) => `Modificar «${name}»`,
  deleting: (name) => `¿Eliminar «${name}»?`,
  noWayBack: "Esta acción no se puede deshacer.",

  inLanguage: (label, language) => `${label} (${language})`,
  untranslated: (language) => `Sin traducción, se muestra el nombre en ${language}.`,

  loading: "Cargando…",
  notShown: "No se puede mostrar esta página",
  unexpected: "Se ha producido un problema inesperado.",
  show: "Mostrar",
  hide: "Ocultar",
  showTyping: "Mostrar lo escrito",
  hideTyping: "Ocultar lo escrito",

  leaving: "¿Salir sin guardar?",
  leavingLoses: "Se perderán sus cambios.",
  keepTyping: "Seguir escribiendo",
  leave: "Salir sin guardar",

  readOnly: "Solo lectura.",
  askAccess: (purpose, tenant) => `${purpose}, pida acceso a un administrador de ${tenant}.`,

  justNow: "Ahora mismo",
  today: "Hoy",
  yesterday: "Ayer",
};
export default common;
