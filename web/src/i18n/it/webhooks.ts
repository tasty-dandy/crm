/** What other programs send to the company: who they are, their contracts, and what is about people. */
import { number, plural } from "../words.ts";

export default {
  title: "Servizi webhook",
  intro: "Un servizio webhook riceve i dati di un altro programma e li dà ai Suoi moduli.",
  none: "Nessun servizio",
  add: "Aggiungere un servizio",
  exposes: (count: number) =>
    count === 0 ? "Nessun metodo esposto" : plural(count, "metodo esposto", "metodi esposti"),

  name: "Nome del servizio",
  example: "Esempio: Negozio online",
  from: "Dove si trova il contratto",
  address: "Indirizzo esterno",
  space: "Contratti in entrata",
  spaceHelp: "I contratti depositati qui possono servire a più servizi.",
  contractAddress: "Indirizzo del contratto",
  read: "Leggere il contratto",
  reading: "Lettura…",
  contract: "Contratto",
  choose: "Scelga un contratto",
  chooseFirst: "Scelga prima un contratto.",
  emptySpace: "Nessun contratto per ora. Ne depositi uno.",
  deposit: "Depositare un contratto",
  depositHelp: "Un file JSON o YAML, salvato subito.",
  nothingSaved: "Non è stato salvato nulla.",
  usedBy: (services: string) => `Usato da ${services}`,
  unused: "Nessun servizio lo usa",
  deleteContract: "Eliminare il contratto",

  here: "Indirizzo di questo ambiente",
  inProduction: "È in produzione. Un ambiente di prova ha il proprio indirizzo e il proprio segreto.",
  inCopy: "È in un ambiente di prova. La produzione ha il proprio indirizzo e il proprio segreto.",
  receivingAddress: "Indirizzo di ricezione",
  secrets: { hmac: "Segreto", api_key: "Chiave API" },
  savedOn: {
    hmac: (day: string) => `Salvato: ${day}`,
    api_key: (day: string) => `Salvata: ${day}`,
  },
  noSecret: { hmac: "Nessun segreto salvato", api_key: "Nessuna chiave salvata" },
  replace: "Sostituire",
  refusedWithoutSecret: "Tutti i messaggi sono rifiutati finché qui non è salvato nulla.",
  secretForOther:
    "La prova d'identità è cambiata: ciò che era salvato non serve più. Nel frattempo tutti i messaggi sono rifiutati.",
  giving: { hmac: "Salvare il segreto", api_key: "Salvare la chiave API" },
  replacing: { hmac: "Sostituire il segreto", api_key: "Sostituire la chiave API" },
  replaces: "Il precedente smette subito di funzionare. Il mittente resta lo stesso.",
  secretHelp: "Lo stesso che ha il mittente. Non sarà mai più mostrato.",
  refusedToday: (count: number, time: string) =>
    `${plural(count, "messaggio rifiutato", "messaggi rifiutati")} oggi, l'ultimo alle ${time}`,
  refusedLately: (count: number, when: string) =>
    `${plural(count, "messaggio rifiutato", "messaggi rifiutati")} negli ultimi 30 giorni. L'ultimo: ${when}`,
  refusedBecause: (told: string, why: string | null) =>
    why ? `${told}. Motivo dell'ultimo rifiuto: ${why}` : `${told}.`,
  refusals: {
    proof: "firma o chiave errata o assente. Verifichi queste impostazioni.",
    time: "marca temporale assente, o a più di 5 minuti dall'ora del CRM.",
    no_secret: "non era salvato nulla per verificare il mittente.",
    unreadable: "il messaggio non è un oggetto JSON leggibile.",
    too_large: "il messaggio supera 1 MB.",
    not_exposed: "il metodo non è esposto.",
    too_many: "troppi messaggi nello stesso minuto.",
  },

  reception: "Ricezione",
  sender: "Mittente",
  senderOfName: "Scritto in ogni messaggio ricevuto. Se vuoto, è ricavato dal nome del servizio.",
  senderHelp: "Scritto in ogni messaggio ricevuto. Quelli già ricevuti conservano il precedente.",
  contractKey: "Identificativo del contratto",
  contractKeyHelp: "Scritto in ogni messaggio ricevuto. Non cambia mai.",
  methodIn: "Metodo letto in",
  methodSources: { field: "Un campo del messaggio", header: "Un'intestazione" },
  methodField: "Nome del campo",
  methodHeader: "Nome dell'intestazione",
  identity: "Prova d'identità",
  proofs: { hmac: "Firma HMAC", api_key: "Chiave API" },
  hmacHelp: "Ogni messaggio è firmato con un segreto che non viene mai inviato.",
  apiKeyHelp: "Meno sicura di una firma: la chiave viaggia in ogni messaggio.",
  algorithm: "Algoritmo",
  weak: (name: string) => `${name} (debole)`,
  weakHelp: "SHA-1 è un algoritmo debole. Lo tenga solo se il mittente non ne offre altri.",
  encoding: "Scrittura della firma",
  encodings: { hex: "Esadecimale" },
  signatureHeader: "Intestazione della firma",
  prefix: "Prefisso",
  signed: "Ciò che è firmato",
  signedParts: { body: "Solo il corpo", timestamp_body: "La marca temporale e il corpo" },
  timestampHeader: "Intestazione della marca temporale",
  separator: "Separatore",
  margin: "Un messaggio firmato a più di 5 minuti dall'ora del CRM è rifiutato.",
  headerNotSigned:
    "La firma non protegge le intestazioni: chi intercetta un messaggio potrebbe cambiarne il metodo.",
  keyHeader: "Intestazione della chiave",

  methods: "Metodi da esporre",
  expose: (method: string) => `Esporre ${method}`,
  count: (exposed: number, all: number) =>
    `${number(exposed)} su ${number(all)} ${exposed === 1 ? "esposto" : "esposti"}`,
  lost: (names: string) => `Questo contratto non ha più: ${names}. Queste scelte saranno tolte al salvataggio.`,
  reserved:
    "Questo contratto descrive campi il cui nome è riservato al CRM, che li aggiunge da sé a ogni messaggio ricevuto:",

  structure: (method: string) => `Struttura di ${method}`,
  quoted: (text: string) => `«${text}»`,
  noBody: "Il contratto non descrive alcun dato JSON per questo metodo.",
  onlyOne: (type: string) => `Questo metodo invia un solo valore: ${type}.`,
  property: "Proprietà",
  model: (name: string) => `Modello ${name}`,
  object: (path: string) => `Oggetto ${path}`,
  message: "Messaggio",
  same: (model: string, many: boolean) => `come ${model}${many ? " (elenco)" : ""}`,
  also: (models: string) => `Anche con le proprietà di ${models}, descritte in un'altra parte.`,
  choice: "Una delle forme possibili",
  required: "obbligatorio",
  optional: "facoltativo",
  kinds: {
    text: "testo",
    number: "numero",
    integer: "numero intero",
    boolean: "sì o no",
    object: "oggetto",
    list: "elenco",
  },
  formats: {
    "date-time": "data e ora",
    date: "data",
    time: "ora",
    email: "e-mail",
    uri: "indirizzo web",
    url: "indirizzo web",
    uuid: "identificativo",
  },
  wraps: { list: "elenco", map: "per nome" },
  or: " o ",
  orEmpty: ", può essere vuoto",
  unsaid: "tipo non indicato",

  personal: "GDPR",
  isPersonal: (what: string) => `GDPR: ${what}`,
  whole: "Tutto questo modello è trattato come personale. Indichi piuttosto le proprietà interessate.",
  shared: (model: string, methods: string) =>
    `Il modello ${model} serve anche a ${methods}: i suoi contrassegni valgono anche lì.`,
  clearing: (model: string) => `Togliere il contrassegno GDPR: ${model}?`,
  clears: (count: number) =>
    count === 1 ? "Anche questa proprietà non sarà più contrassegnata:" : "Anche queste proprietà non saranno più contrassegnate:",
  clear: "Togliere i contrassegni",

  /** What a message is about. */
  identifier: {
    title: (method: string) => `Identificativo di ${method}`,
    help: "Dice di che cosa parla un messaggio, per esempio di quale ordine. Due messaggi sullo stesso ordine hanno lo stesso identificativo.",
    way: "Da dove viene l'identificativo",
    ways: { none: "Nessun identificativo", fields: "Uno o più campi", expression: "Un'espressione JSLT" },
    field: "Campo",
    addField: "Aggiungere un altro campo",
    choose: "Scelga un campo",
    joined: "I campi sono uniti in quest'ordine, separati da «/».",
    gone: "Il contratto non ha questo campo.",
    noField: "Il contratto non descrive alcun campo adatto. Scriva piuttosto un'espressione.",
    missingField: "Scelga almeno un campo.",
    expression: "Espressione",
    expressionHelp: "Legge il messaggio ricevuto: $.numero per un campo, [$.boutique, $.numero] per unirne due.",
    missingExpression: "Scriva un'espressione.",
    wrongAt: ({ line, column }: { line: number | null; column: number | null }) =>
      line === null
        ? "Questa espressione non può funzionare."
        : `Errore alla riga ${number(line)}${column === null ? "" : `, colonna ${number(column)}`}.`,
    shorten: "Abbreviare l'identificativo",
    shortenHelp: "Avrà sempre 16 caratteri. L'originale è conservato accanto.",
    personal:
      "Questo identificativo ha il contrassegno GDPR: è calcolato con un dato personale. Anche abbreviato, indica ancora la stessa persona.",
    try: "Provare sull'ultimo messaggio ricevuto",
    trying: "Prova in corso…",
    obtained: "Identificativo ottenuto",
    original: "Originale",
    noMessage: "Nessun messaggio di questo metodo è ancora conservato qui.",
    changing: "Cambiare l'identificativo?",
    changes: (methods: string) => `Sono già stati ricevuti messaggi per ${methods}.`,
    mayChange: (methods: string) => `La produzione potrebbe aver già ricevuto messaggi per ${methods}.`,
    consequence:
      "I prossimi messaggi avranno un altro identificativo: le nuove schede non ritroveranno più le precedenti. I messaggi già ricevuti conservano il loro.",
    saveAnyway: "Salvare comunque",
  },

  versions: {
    one: "Versione del contratto",
    two: "Due versioni del contratto",
    version: "Versione",
    state: "Stato",
    last: "Ultimo messaggio in produzione",
    transactions: "Transazioni",
    see: (version: string) => `Vedi ${version}`,
    shown: "(mostrata sotto)",
    given: (version: string) => `Contratto ${version}`,
    accepted: "Accettata",
    prepared: "In preparazione",
    noMessage: "Nessuno",
    noTransaction: "Nessuna",
    states: {
      ready: (count: number) => plural(count, "pronta", "pronte"),
      review: (count: number) => `${number(count)} da rivedere`,
      check: (count: number) => `${number(count)} da verificare`,
    },
    saveFirst: "Salvi prima ciò che ha modificato in questa pagina.",
    contractOf: (version: string) => `Contratto di ${version}`,

    changes: (version: string) => `Cosa cambia con ${version}`,
    changesFrom: (version: string) => `Cosa cambia rispetto a ${version}`,
    looks: { removed: "Rimosso", added: "Aggiunto", changed: "Modificato" },
    method: "Metodo",
    whole: "Tutto il messaggio",
    becomes: (before: string, after: string) => `era: ${before}, diventa: ${after}`,
    otherType: "cambia tipo",
    nowOptional: "diventa facoltativo",
    nowRequired: "diventa obbligatorio",
    more: "Altre modifiche non sono mostrate.",
    toReview: (fields: string) => `la transazione legge ${fields}. È da rivedere.`,
    toCheck: "la transazione è da verificare. Il CRM non può sapere tutto ciò che legge.",
    renamed: (former: string, next: string) =>
      `Un metodo rimosso può avere un altro nome in ${next}. Può copiarvi la sua impostazione di ${former}.`,
    copyOf: (method: string) => `Copia l'impostazione di ${method}`,
    copyHelp: "Il suo identificativo e la sua transazione sono copiati, e il metodo scelto viene esposto.",
    copyTo: (version: string) => `Metodo di ${version}`,
    chooseMethod: "Scelga un metodo",
    nowhere: (version: string) => `Tutti i metodi di ${version} hanno già una transazione.`,

    addHelp: (version: string) =>
      `Ciò che ha impostato per ${version} viene copiato. Poi ogni versione ha le proprie impostazioni.`,
    same: (version: string) => `Questo contratto è lo stesso di ${version}. Non c'è nulla da aggiungere.`,
    confirmAdd: "Aggiungi questa versione",

    removeThis: (version: string) => `Elimina ${version}`,
    onlyOther: (version: string) =>
      `Quando queste modifiche saranno applicate in produzione, saranno accettati solo i messaggi di ${version}.`,
    lastOf: (version: string, when: string) => `Ultimo messaggio di ${version} in produzione: ${when}.`,
    neverOf: (version: string) => `Nessun messaggio di ${version} è arrivato in produzione.`,
    noError: "Nessun messaggio in errore.",
    errors: (count: number) =>
      count === 1
        ? "1 messaggio è ancora in errore: non potrà più essere rielaborato."
        : `${number(count)} messaggi sono ancora in errore: non potranno più essere rielaborati.`,
    takesAway: (version: string) =>
      `Le transazioni di ${version} sono eliminate con essa. I suoi messaggi e le sue schede restano.`,

    recognise: "Riconoscere la versione",
    where: "Dove leggere la versione",
    whereHelp:
      "Il mittente può scrivervi v1 o v2, oppure la versione che il contratto si dà. Altrimenti il CRM confronta il messaggio con i contratti.",
    nowhereTold: "Il messaggio non la dice",
    field: "Campo della versione",
    header: "Intestazione della versione",
    unknown: "Se la versione è sconosciuta",
    unknownHelp: "Quando il messaggio rispetta entrambi i contratti e nulla permette di distinguerli.",
    policies: {
      error: "Mettere in errore",
      oldest: "Trattare come la più vecchia",
      newest: "Trattare come la più recente",
    },
  },

  /** How long the messages are kept as they came. */
  retention: {
    title: "Durata di conservazione dei messaggi",
    after: "Dopo questo numero di giorni",
    what: "Cosa viene fatto",
    actions: { anonymise: "Anonimizzare i campi «GDPR»", erase: "Cancellare il messaggio" },
    help: {
      anonymise: "Anche i campi che il contratto non descrive vengono svuotati. Le schede create da questi messaggi non cambiano.",
      erase: "Il registro conserva il servizio, il metodo, la data e il risultato. Le schede create da questi messaggi non cambiano.",
    },
    atMost: (days: number) => `${plural(days, "giorno", "giorni")} al massimo: è il limite dell'azienda.`,
    days: (days: number) => plural(days, "giorno", "giorni"),

    maximum: "Durata massima di conservazione dei messaggi, in giorni",
    maximumHelp: "Nessun servizio può conservare i suoi messaggi più a lungo. Se vuoto, non c'è alcun limite.",
    saved: "Salvato.",
    above: "Ridurre la durata di questi servizi?",
    aboveHelp: (max: string) => `Conservano i messaggi più a lungo. La loro durata passa a ${max}:`,
    aboveOne: (service: string, days: string) => `${service}: ${days} attualmente`,
    later: "Il numero di messaggi interessati sarà indicato al momento di applicare queste modifiche in produzione.",
    reduce: "Ridurre la durata",

    confirm: "Modificare anche i messaggi già ricevuti?",
    touched: (count: number) =>
      `${plural(count, "messaggio già ricevuto è interessato", "messaggi già ricevuti sono interessati")}: ciò che è GDPR e la data prevista vengono ricalcolati.`,
    atOnce: (count: number) =>
      `${plural(count, "messaggio sarà anonimizzato o cancellato", "messaggi saranno anonimizzati o cancellati")} subito. Non si potrà tornare indietro.`,
    save: "Salvare e ricalcolare",
    received: "Messaggi già ricevuti",

    fresh: "Nuova, da rivedere",
    freshHelp: (version: string) => `Alcune proprietà non erano in ${version}. Indichi se sono GDPR.`,
    freshMethod: (version: string) => `Questo metodo non era in ${version}. Rilegga tutte le sue proprietà e indichi quali sono GDPR.`,
  },

  askDeletion: "Eliminare il servizio…",
  delete: "Eliminare il servizio",
  deletes:
    "Le sue impostazioni, il suo indirizzo e il suo segreto saranno eliminati con esso, in questo ambiente. I suoi messaggi saranno rifiutati; quelli già ricevuti restano nel registro. Non si potrà tornare indietro.",
};
