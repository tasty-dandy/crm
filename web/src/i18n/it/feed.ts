/** What an administrator exposes to the programs that make reports. */
import { number, plural } from "../words.ts";

export default {
  title: "Dati per i report",
  subtitle: (tenant: string) =>
    `Ciò che un programma come Excel o Power BI può leggere in ${tenant}.`,
  seenByAll: "Chi apre un report vede tutto ciò che la chiave ha letto, quali che siano i suoi diritti qui.",
  exposed: "Dati esposti",
  count: (count: number, all: number) => `${plural(count, "oggetto", "oggetti")} su ${all}`,
  none: "Per ora non è esposto nulla.",
  noneHelp:
    "Selezioni gli oggetti di cui i Suoi report hanno bisogno. Un programma li leggerà poi con una chiave API, senza mai poter modificare nulla qui.",
  base: "Modulo di base",
  module: (name: string) => `Modulo ${name}`,
  /** Under the name of an object. */
  people: "I responsabili delle schede.",
  with: (tables: string) => `Con: ${tables}.`,
  lists: (lists: string) => `Elenchi: ${lists}.`,
  columns: (count: number, all: number) => `${plural(count, "colonna", "colonne")} su ${all}`,
  choose: "Colonne",
  columnsOf: (object: string) => `Colonne di «${object}»`,
  /** Beside a column. */
  personal: "GDPR",
  isNew: "Nuovo",
  always: "sempre",
  several: "più valori",
  fresh: "Nuove colonne attendono la Sua scelta",
  freshHelp: "Contengono un dato personale: non escono finché non le seleziona.",
  personalOut: (count: number) =>
    count === 1 ? "Esce 1 colonna «GDPR»" : `Escono ${count} colonne «GDPR»`,
  personalComing: (count: number) =>
    count === 1 ? "Uscirà 1 colonna «GDPR»" : `Usciranno ${count} colonne «GDPR»`,
  kept: "La Sua scelta sarà conservata nella cronologia.",
  losing: "Non esporre più questi dati?",
  losingHelp:
    "I report che li usano potrebbero non aggiornarsi più. Ciò che è già stato caricato altrove vi rimane.",
  lose: "Non esporli più",
  cancelling: "Annullare le modifiche?",
  forget: "Annulla le modifiche",
  /** In the history. */
  noColumn: "nessuna",
  readers: "Connessioni che leggono questi dati",
  createKey: "Crea una chiave API",
  /** `right`: its name. */
  readersHelp: (right: string) =>
    `Una chiave API li legge se il suo profilo di accesso ha il diritto «${right}». Dura al massimo un anno.`,
  noReader: "Per ora nessuna chiave API legge questi dati.",
  address: "Indirizzo da dare al programma",
  howTo: "Come collegare Excel o Power BI",
  steps: [
    "Crei un profilo di accesso con il diritto di leggere i dati per i report e quello di vedere gli oggetti voluti, poi una chiave API.",
    "In Excel: Dati, Recupera dati, Da altre origini, Da feed OData. In Power BI: Recupera dati, Feed OData.",
    "Incolli l'indirizzo qui sopra.",
    "Scelga l'autenticazione «Di base». Metta un nome utente qualsiasi, e la chiave come password.",
    "Selezioni le tabelle volute: i loro collegamenti sono già noti.",
  ],
  keyOf: (owner: string) => `Chiave API di ${owner}`,
  readAt: (moment: string) => `Ultima lettura: ${moment}`,
  neverRead: "Mai usata",
  until: (day: string) => `Fino al ${day}`,
  endsIn: (days: number) =>
    days === 0 ? "Termina oggi" : `Termina tra ${plural(days, "giorno", "giorni")}`,
  tooLong: "Rifiutata: dura più di un anno",
  /** When an access profile gets the right, and where a key is made. */
  longKeys: (count: number, names: string) =>
    count === 1
      ? `Questa chiave dura più di un anno: ${names}. Mantiene la sua fine e gli altri diritti, ma non potrà leggere i dati per i report.`
      : `Queste chiavi durano più di un anno: ${names}. Mantengono la loro fine e gli altri diritti, ma non potranno leggere i dati per i report.`,
  aYear: "Questo profilo di accesso legge i dati per i report: la chiave dura al massimo un anno.",
  onlyYours: (objects: string) =>
    `Il Suo ruolo non Le mostra tutte le schede (${objects}): i report fatti con questa chiave avranno solo quelle che vede.`,
  /** When someone is anonymised. */
  copies: "Altrove possono restare delle copie.",
  copiesHelp: (count: number, names: string) =>
    count === 1
      ? `Questa connessione legge i contatti per dei report: ${names}. Chieda che i dati vi siano aggiornati.`
      : `Queste connessioni leggono i contatti per dei report: ${names}. Chieda che i dati vi siano aggiornati.`,

  /** The same data, sent each night. */
  snowflake: {
    title: "Invio a Snowflake",
    intro: "Ogni notte il CRM può inviare questi stessi dati all'account Snowflake della sua azienda. Ogni invio sostituisce il precedente.",
    seenByAll: "Vengono inviate tutte le schede, senza tenere conto dei diritti di ciascuno. Poi è Snowflake a decidere chi le legge e a fatturare il calcolo.",
    account: "Account Snowflake",
    accountHelp: "Per esempio «miaorg-mioaccount», o l'indirizzo del suo account.",
    hour: "Ogni notte alle",
    hourHelp: (timezone: string) => `Ora di ${timezone}.`,
    names: "Nomi usati in Snowflake",
    username: "Utente",
    role: "Ruolo",
    warehouse: "Warehouse",
    database: "Database",
    schema: "Schema",
    toDo: "Resta da aprire l'accesso in Snowflake",
    toDoHelp: "Un amministratore di Snowflake esegue questo script una sola volta, poi lei prova la connessione. Prima non viene inviato nulla.",
    script: "Script da eseguire in Snowflake",
    scriptHelp: (role: string) =>
      `Il CRM prova la sua identità con una chiave: non c'è password. Dia il ruolo ${role}_READER a chi deve leggere i dati. L'ultima riga vale per tutto l'account: evita che i dati inviati si leggano nella cronologia delle query.`,
    ready: "L'invio è attivo.",
    waiting: (hour: string) => `Il primo invio partirà alle ${hour}.`,
    sent: (moment: string, tables: number, rows: number) =>
      `Ultimo invio: ${moment}, ${plural(tables, "tabella", "tabelle")}, ${plural(rows, "riga", "righe")}.`,
    sending: "Invio in corso…",
    failed: (moment: string) => `L'invio del ${moment} non è riuscito.`,
    retry: "I dati dell'ultimo invio riuscito restano al loro posto. Il CRM riprova ogni ora.",
    tried: "La connessione funziona.",
    stopping: "Interrompere l'invio a Snowflake?",
    stoppingHelp: "Il CRM dimentica la sua chiave e non invia più nulla. Le tabelle già in Snowflake vi restano: le elimini lì se necessario.",
  },

  /** What an administrator prepares: some records of an object, and some columns. */
  prepared: {
    views: "Viste preparate",
    viewsHelp: "Una vista è una tabella in più per i Suoi report: solo alcune schede e alcune colonne. Esce anche se il suo oggetto non è selezionato qui sopra.",
    noView: "Per ora nessuna vista.",
    newView: "Prepara una vista",
    viewOf: (object: string, columns: number, guard: string | null) =>
      `${object} · ${guard ?? "tutte le schede"} · ${plural(columns, "colonna", "colonne")}`,
    broken: "Da correggere",
    brokenHelp: "Qualcosa di cui questa vista ha bisogno non c'è più, o il suo guard dipende da chi guarda. Potrebbe non uscire più: la corregga.",
    viewIntro: "Una vista preparata: una tabella in più per i Suoi report, solo con queste schede e queste colonne.",
    gone: "Questa vista non esiste più",
    name: "1. Nome",
    keyHelp: "Il nome tecnico poi non cambia più.",
    keyKept: "Il nome tecnico non cambia più.",
    key: "Nome tecnico, in inglese",
    keyExample: "active_customers",
    records: "2. Quali schede",
    recordsHelp: "Un oggetto, e un guard per filtrare. Le schede archiviate non escono.",
    object: "Oggetto",
    guard: "Tieni solo (guard, facoltativo)",
    everything: "Tutte le schede",
    met: (met: number, total: number) => `${plural(met, "scheda", "schede")} su ${number(total)}`,
    seeThem: "Vedile",
    hiddenObject: "Questo oggetto non è esposto per intero: usciranno solo queste schede e queste colonne.",
    wholeObject: "Questo oggetto è esposto anche per intero, con le colonne selezionate per esso.",
    which: "3. Quali colonne",
    whichHelp: "Quelle dell'oggetto, e quelle di un oggetto collegato quando è uno solo.",
    identifier: "Identificativo",
    preview: "4. Anteprima",
    previewHelp: "Le prime righe, come le leggerà un report.",
    noRow: "Nessuna scheda da mostrare.",
    chooseFirst: "Selezioni almeno una colonna.",
    empty: "Vuoto",
    yes: "Sì",
    no: "No",
    losingColumns: "Togliere queste colonne?",
    losingColumnsHelp: "I report che le usano potrebbero non aggiornarsi più.",
    withdraw: "Togli le colonne",
    deleting: (name: string) => `Eliminare la vista «${name}»?`,
    deletingHelp: "I report che la usano non si aggiorneranno più. Nessuna scheda viene eliminata.",
    askDeletion: "Elimina la vista…",
  },
};
