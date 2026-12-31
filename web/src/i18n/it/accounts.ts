import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const accounts: Texts["accounts"] = {
  statuses: { prospect: "Potenziale cliente", customer: "Cliente", inactive: "Inattivo" },
  kind: {
    edit: "Modifica l'azienda",
    toEdit: "Per modificare le aziende",
    archived: "Azienda archiviata.",
    nowArchived: "L'azienda è ora archiviata.",
    nowRestored: "L'azienda è stata ripristinata.",
    unknown: "Azienda non trovata",
    unknownHelp: "Controlli l'indirizzo o cerchi l'azienda nell'elenco.",
  },
  /** Its page, for those who compose it. */
  page: {
    from: "Un'azienda",
    seenBy: "I ruoli che hanno il diritto di vedere le aziende.",
    createFirst: "Crei un'azienda per vedere la scheda con dati reali.",
  },
  list: {
    search: "Cerca un nome",
    create: "Nuova azienda",
    archived: "Aziende archiviate",
    noneArchived: "Nessuna azienda archiviata",
    seeArchived: "Vedi le aziende archiviate",
    seeAll: "Torna alle aziende",
    welcome: "Il Suo primo cliente La aspetta",
    welcomeHelp: "Aggiunga un'azienda per iniziare. Bastano poche informazioni.",
    noMatch: "Nessuna azienda corrispondente",
    noMatchHelp: "Provi un altro nome o meno filtri.",
    count: (count) => plural(count, "azienda", "aziende"),
  },
  account: "Azienda",
  allStatuses: "Tutti gli stati",
  allIndustries: "Tutti i settori",
  noIndustry: "Senza settore",
  lastChange: "Ultima modifica",

  create: "Crea l'azienda",
  toCreate: "Per creare un'azienda",
  askedForEach: (tenant) => `Richiesto da ${tenant} per ogni azienda.`,
  restLater: "Il resto si completa dopo, dalla scheda.",

  progress: "Avanzamento",
  makeCustomer: "Rendi cliente",
  makeCustomerAgain: "Rendi di nuovo cliente",
  bravo: "Complimenti!",
  nowCustomer: (name) => `${name} è ora un Suo cliente.`,
  customerAgain: (name) => `${name} è di nuovo un Suo cliente.`,
  seeParent: "Vedi l'azienda madre",
  hiddenParent: "Un'azienda che Lei non vede",

  addAddress: "Aggiungi un indirizzo",
  editAddress: "Modifica l'indirizzo",
  removeThisAddress: (line) => `Rimuovi l'indirizzo ${line}`,
  noAddress: "Nessun indirizzo",
  usedFor: "Usato per",
  addressLine: "Indirizzo",
  addressMore: "Informazioni aggiuntive",
  postalCode: "CAP",
  city: "Città",
  country: "Paese",
  countryAtFirst: (tenant) => `All'inizio, quello di ${tenant}.`,
  withoutCountry: "Senza paese, non si verifica nulla.",
  /** Beside an address. */
  isPrimary: "Principale",
  primaryHelp: "La sua città appare in cima alla scheda.",
  replacesPrimary: (which: string) => `Prenderà il posto di «${which}».`,
  /** After an address, in the history. */
  notPrimary: (which: string) => `${which} non è più l'indirizzo principale`,
  saveAddress: "Salva l'indirizzo",
  removingAddress: "Rimuovere questo indirizzo?",
  removeAddress: "Rimuovi l'indirizzo",
  addressAdded: "ha aggiunto un indirizzo",
  addressUpdated: "ha modificato un indirizzo",
  addressRemoved: "ha rimosso un indirizzo",
  statusChanged: "ha cambiato lo stato",

  industries: {
    noneYet: "Nessun settore per ora. Un amministratore li crea in «Moduli».",
    deleted: "Settore eliminato",
  },
};
export default accounts;
