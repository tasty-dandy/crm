/** Customer accounts, and what they may use. */
import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const customers: Texts["customers"] = {
  title: "Account cliente",
  intro: "Dia a ogni account cliente il necessario per creare le sue società.",
  none: "Ancora nessun account cliente. Chi si registra crea il proprio.",
  createdBy: (name, email, when) => `Creato da ${name} (${email}). ${when}.`,
  without: "Senza risorse",
  allocate: "Assegna risorse",
  allocateThis: "Assegna",
  tenants: "Numero di società",
  tenantsOf: (count, max) =>
    `${plural(count, "società", "società")}${max === null ? ", senza limite" : ` su ${max}`}`,
  unlimited: "Senza limite",
  spaceOf: (used, space) => `${used} su ${space}`,
  unknownUse: "Spazio occupato sconosciuto",
  space: "Spazio per tutte, in GB",
  server: "Server delle prossime società",
  left: (size) => `${size} da assegnare`,
  noSpace: "Spazio da impostare",
  over: (left) => `Su questo server restano solo ${left} da assegnare. Può continuare, ma potrebbe riempirsi.`,
  fewer: (count) =>
    `Questo account cliente ha già ${plural(count, "società", "società")}. Nessuna verrà eliminata, ma non potrà crearne altre.`,
  less: (used) => `Le sue società occupano già ${used}. Non verrà eliminato nulla.`,
  moved: "Le sue società attuali restano sul loro server. Solo le prossime andranno su questo.",
  allocated: (size) => `${size} assegnati ad account cliente`,
  inUse: "Questo server è assegnato ad account cliente: non può essere rimosso.",
  levels: { soon_full: "Quasi pieno", full: "Spazio pieno", blocked: "Inserimento bloccato" },
  addSpace: "Aggiungi spazio",
  addSpaceTo: (name) => `Aggiungi spazio a ${name}`,
  warnings: {
    soon_full: "Lo spazio è quasi pieno.",
    full: "Lo spazio è pieno.",
    blocked: "L'inserimento è bloccato.",
    soonHelp: "Chieda altro spazio prima di raggiungere il limite.",
    fullHelp: (limit) =>
      `A ${limit} nessuno potrà più salvare nulla. Non può più creare società.`,
    blockedHelp:
      "I Suoi team possono consultare ed eliminare, ma non salvare più nulla, finché un amministratore del CRM non aggiunge spazio.",
    blockedForMembers:
      "Lo spazio della Sua società è pieno. Può consultare ed eliminare, ma non aggiungere né modificare nulla. Avvisi l'amministratore della Sua società.",
  },
  mine: {
    tenants: "Società",
    countOf: (count, max) =>
      max === null ? `${count}, senza limite` : `${count} su ${max}`,
    space: "Spazio",
    free: (size) => `${size} disponibili`,
    first: "Crei la Sua prima società",
    full: (max) =>
      `Il Suo account cliente ha raggiunto il limite: ${max} società. Per crearne un'altra, si rivolga all'amministratore del CRM.`,
    yoursToGive: "Spetta a Lei assegnargli un server e dello spazio, dato che amministra questo CRM.",
    administrator: "Lei amministra questo CRM.",
    own: "Le Sue società",
    ownHelp: "Per creare società serve un account cliente. Può averne uno anche Lei.",
  },
};
export default customers;
