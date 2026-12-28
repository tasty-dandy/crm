/** Customer accounts, and what they may use. */
import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const customers: Texts["customers"] = {
  title: "Account cliente",
  intro: "Dia a ogni account cliente il necessario per creare le sue aziende.",
  none: "Ancora nessun account cliente. Chi si registra crea il proprio.",
  createdBy: (name, email, when) => `Creato da ${name} (${email}). ${when}.`,
  without: "Senza risorse",
  allocate: "Assegna risorse",
  allocateThis: "Assegna",
  tenants: "Numero di aziende",
  tenantsOf: (count, max) =>
    `${plural(count, "azienda", "aziende")} su ${max}`,
  spaceOf: (used, space) => `${used} su ${space}`,
  unknownUse: "Spazio occupato sconosciuto",
  space: "Spazio per tutte, in GB",
  server: "Server delle prossime aziende",
  left: (size) => `${size} da assegnare`,
  noSpace: "Spazio da impostare",
  over: (left) => `Su questo server restano solo ${left} da assegnare. Può continuare, ma potrebbe riempirsi.`,
  fewer: (count) =>
    `Questo account cliente ha già ${plural(count, "azienda", "aziende")}. Nessuna verrà eliminata, ma non potrà crearne altre.`,
  less: (used) => `Le sue aziende occupano già ${used}. Non verrà eliminato nulla.`,
  moved: "Le sue aziende attuali restano sul loro server. Solo le prossime andranno su questo.",
  allocated: (size) => `${size} assegnati ad account cliente`,
  inUse: "Questo server è assegnato ad account cliente: non può essere rimosso.",
};
export default customers;
