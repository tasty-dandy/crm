import type { Texts } from "../index.ts";

const common: Texts["common"] = {
  colon: ": ",
  optional: "(facoltativo)",
  name: "Nome",
  type: "Tipo",
  required: "Obbligatorio",
  yes: "Sì",
  no: "No",
  notFilled: "Non indicato",
  administrator: "Amministratore",
  member: "Membro",

  save: "Salva",
  cancel: "Annulla",
  close: "Chiudi",
  edit: "Modifica",
  change: "Cambia",
  delete: "Elimina",
  remove: "Rimuovi",
  add: "Aggiungi",
  archive: "Archivia",
  restore: "Ripristina",
  retry: "Riprova",

  editThis: (name) => `Modifica ${name}`,
  deleteThis: (name) => `Elimina ${name}`,
  removeThis: (name) => `Rimuovi ${name}`,
  archiveThis: (name) => `Archivia ${name}`,
  restoreThis: (name) => `Ripristina ${name}`,
  moveUp: (name) => `Sposta su ${name}`,
  moveDown: (name) => `Sposta giù ${name}`,
  editing: (name) => `Modifica «${name}»`,
  deleting: (name) => `Eliminare «${name}»?`,
  noWayBack: "L'operazione non si può annullare.",

  inLanguage: (label, language) => `${label} (${language})`,
  untranslated: (language) => `Senza traduzione viene mostrato il nome in ${language}.`,

  loading: "Caricamento…",
  notShown: "Impossibile mostrare questa pagina",
  unexpected: "Si è verificato un problema imprevisto.",
  show: "Mostra",
  hide: "Nascondi",
  showTyping: "Mostra il testo digitato",
  hideTyping: "Nascondi il testo digitato",

  leaving: "Uscire senza salvare?",
  leavingLoses: "Le modifiche andranno perse.",
  keepTyping: "Continua a scrivere",
  leave: "Esci senza salvare",

  readOnly: "Sola lettura.",
  askAccess: (purpose, tenant) =>
    `${purpose}, chieda l'accesso a un amministratore di ${tenant}.`,

  justNow: "Proprio ora",
  today: "Oggi",
  yesterday: "Ieri",
};
export default common;
