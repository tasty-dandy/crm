import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const contacts: Texts["contacts"] = {
  kind: {
    edit: "Modifica il contatto",
    toEdit: "Per modificare i contatti",
    archived: "Contatto archiviato.",
    nowArchived: "Il contatto è ora archiviato.",
    nowRestored: "Il contatto è stato ripristinato.",
    unknown: "Contatto non trovato",
    unknownHelp: "Controlli l'indirizzo o cerchi il contatto nell'elenco.",
  },
  list: {
    search: "Cerca un nome, un'e-mail, un numero",
    create: "Nuovo contatto",
    archived: "Contatti archiviati",
    noneArchived: "Nessun contatto archiviato",
    seeArchived: "Vedi i contatti archiviati",
    seeAll: "Torna ai contatti",
    welcome: "Il Suo primo contatto La aspetta",
    welcomeHelp: "Aggiunga una persona per iniziare. Basta il nome.",
    noMatch: "Nessun contatto corrispondente",
    noMatchHelp: "Provi un altro nome o meno filtri.",
    count: (count) => plural(count, "contatto", "contatti"),
  },
  contact: "Contatto",
  noContact: "Nessun contatto",
  noAccount: "Nessuna azienda",
  noJobTitle: "Senza ruolo",
  ofAccount: (account) => <>Contatti di {account}</>,
  seeAll: "Vedi tutti i contatti",
  seeThese: (count) => `Vedi i ${count} contatti`,

  create: "Crea il contatto",
  toCreate: "Per creare un contatto",
  roleAt: (account) => `Il suo ruolo presso ${account}.`,
  askedForEach: (tenant) => `Richiesto da ${tenant} per ogni contatto.`,

  addContact: "Aggiungi un contatto",
  addAccount: "Aggiungi un'azienda",
  account: "Azienda",
  notKnownYet: "Questa persona non è ancora tra i Suoi contatti?",
  createOne: "Crea un contatto",
  searchContact: "Cerca un contatto",
  searchAccount: "Cerca un'azienda",
  noAccountFound: "Nessuna azienda corrispondente.",
  noContactFound: "Nessun contatto corrispondente.",
  chooseInList: "Scelga dall'elenco.",
  someoneAt: (contact, account) => `${contact} presso ${account}`,
  editJobTitle: (name) => `Modifica il ruolo: ${name}`,
  saveJobTitle: "Salva il ruolo",
  removingLink: "Rimuovere questo collegamento?",
  removingLinkHelp: (contact, account) =>
    `${contact} non sarà più un contatto di ${account}. Entrambe le schede vengono conservate.`,
  removeLink: "Rimuovi il collegamento",

  accountAdded: "ha aggiunto un'azienda",
  accountRemoved: "ha rimosso un'azienda",
  jobTitleChanged: "ha cambiato il ruolo",

  reach: "Recapiti",
  noReach: "Nessuna e-mail e nessun telefono",
  emails: {
    label: "E-mail",
    add: "Aggiungi un'e-mail",
    edit: "Modifica l'e-mail",
    removing: "Rimuovere questa e-mail?",
    added: "ha aggiunto un'e-mail",
    updated: "ha modificato un'e-mail",
    removed: "ha rimosso un'e-mail",
  },
  phones: {
    label: "Telefono",
    add: "Aggiungi un telefono",
    edit: "Modifica il telefono",
    removing: "Rimuovere questo telefono?",
    added: "ha aggiunto un telefono",
    updated: "ha modificato un telefono",
    removed: "ha rimosso un telefono",
  },
  emailTypes: {
    title: "Tipi di e-mail",
    help: "Le scelte proposte per l'e-mail di un contatto, in questo ordine.",
    example: "Esempio: Fatturazione",
  },
  phoneTypes: {
    title: "Tipi di telefono",
    help: "Le scelte proposte per il telefono di un contatto, in questo ordine.",
    example: "Esempio: Centralino",
  },
  /** Fields that a contact had before its lists. */
};
export default contacts;
