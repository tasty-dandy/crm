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
  /** Its page, for those who compose it. */
  page: {
    from: "Un contatto",
    seenBy: "I ruoli che hanno il diritto di vedere i contatti.",
    createFirst: "Crei un contatto per vedere la scheda con dati reali.",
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
  changeLink: "Modifica il collegamento",
  editLink: (name) => `Modifica il collegamento: ${name}`,
  removingLink: "Rimuovere questo collegamento?",
  removingLinkHelp: (contact, account) =>
    `${contact} non sarà più un contatto di ${account}. Entrambe le schede vengono conservate.`,
  removeLink: "Rimuovi il collegamento",

  accountAdded: "ha aggiunto un'azienda",
  accountRemoved: "ha rimosso un'azienda",
  jobTitleChanged: "ha cambiato il ruolo",
  linkChanged: "ha modificato il collegamento con un'azienda",

  /** Nobody can tell who it was any more. */
  anonymising: {
    title: (name) => `Anonimizzare ${name}?`,
    gone: "Il nome, le e-mail, i telefoni e gli altri dati personali scompaiono dalla scheda, dalla cronologia e dai messaggi ricevuti.",
    shared: (count) =>
      count === 1
        ? "1 messaggio ricevuto parla anche di un'altra persona."
        : `${count} messaggi ricevuti parlano anche di altre persone.`,
    /** About the data of the others there. */
    sharedHelp: (count) =>
      count === 1
        ? "Anche i suoi dati verranno svuotati."
        : "Anche i loro dati verranno svuotati.",
    see: "Vederlo",
    final: "È definitivo.",
    finalHelp: "Nessuno potrà tornare indietro.",
    inactive: "Disattivata",
    by: (when, person) => (person ? `Anonimizzata il ${when} da ${person}.` : `Anonimizzata il ${when}.`),
    closed: "Questa scheda non si può più modificare.",
    told: "ha anonimizzato la persona",
  },
  retention: {
    title: "Dati personali",
    copy: "In un ambiente di prova, i contatti sono già mascherati. La durata si imposta in produzione.",
    without: "Persone senza attività",
    after: "Anonimizzare un contatto dopo",
    years: (years) =>
      years === 1 ? "1 anno senza attività" : `${years} anni senza attività`,
    help: "Da 1 a 10 anni. Le aziende non sono interessate.",
    activity: "Che cosa conta come attività:",
    activities: [
      "la sua scheda viene creata o modificata;",
      "un appuntamento, un'opportunità o un altro elemento viene collegato alla sua scheda;",
      "un messaggio ricevuto da un altro programma parla della persona.",
    ],
    reading: "Consultare la scheda non conta.",
    shorter: (years, count) => {
      const after = years === 1 ? "1 anno" : `${years} anni`;
      return count === 1
        ? `Con ${after}, 1 contatto sarà anonimizzato tra 30 giorni.`
        : `Con ${after}, ${count} contatti saranno anonimizzati tra 30 giorni.`;
    },
    shorterHelp: (count) =>
      count === 1
        ? "È definitivo. Fino ad allora può ancora conservarlo."
        : "È definitivo. Fino ad allora può ancora conservarli.",
    see: (count) => (count === 1 ? "Vedere il contatto" : `Vedere i ${count} contatti`),
    change: (years) => (years === 1 ? "Passare a 1 anno" : `Passare a ${years} anni`),
    added: (years) =>
      years === 1 ? "Anonimizzati passando a 1 anno" : `Anonimizzati passando a ${years} anni`,
    soon: "Presto anonimizzati",
    nobody: "Nessuno. Un contatto appare qui 30 giorni prima.",
    told: (count) =>
      count === 1
        ? "1 contatto. Senza intervenire, lo sarà alla data indicata."
        : `${count} contatti. Senza intervenire, lo saranno alla data indicata.`,
    noAccount: "Senza azienda.",
    dates: (last, due) => `Ultima attività il ${last}. Anonimizzazione il ${due}.`,
    kept: "ha conservato il contatto più a lungo",
  },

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
};
export default contacts;
