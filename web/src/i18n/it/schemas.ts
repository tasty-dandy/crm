import type { Texts } from "../index.ts";

const schemas: Texts["schemas"] = {
  toEdit: "Per modificare le proprietà",
  types: {
    text: "Testo",
    number: "Numero",
    date: "Data",
    boolean: "Sì o no",
    list: "Elenco di valori",
    link: "Collegamento a un oggetto",
    file: "File",
    object: "Gruppo di campi",
  },
  format: "Formato",
  formats: {
    single_line: "Una riga",
    multiline: "Più righe",
    mermaid: "Diagramma Mermaid",
  },
  formatHelp: {
    single_line: "Un campo su una sola riga.",
    multiline: "Un campo grande, su tutta la larghezza.",
    mermaid: "Si scrive il testo del diagramma e il diagramma appare sotto, su tutta la larghezza.",
  },
  diagram: "Diagramma",
  diagramOf: (name: string) => `Diagramma: ${name}`,
  diagramExample: "Esempio: flowchart LR, poi a capo A[Preventivo] --> B[Ordine]",
  /** `line`: where to look, if it is known. */
  notDrawn: (line: number | null): string =>
    line === null ? "Questo diagramma non può essere disegnato." : `Questo diagramma non può essere disegnato: controlli la riga ${line}.`,
  keptAnyway: "Il testo sarà conservato così com'è.",

  groupDeletedToo: "Verranno eliminati anche i campi di questo gruppo.",

  example: "Esempio: Fatturato",
  typeHelp: "Il tipo può cambiare finché nessuna scheda ha un valore in questo campo.",
  typeInUse: "Alcune schede hanno già un valore in questo campo: il tipo non può più cambiare.",
  groupExample:
    "Esempio: delle sedi, con una città e una superficie. Sceglierà i campi subito dopo.",
  repeatable: "Ripetibile in una scheda",
  several: "Più valori possibili",
  personal: "Dato personale (GDPR)",
  personalHelp:
    "Permette di riconoscere qualcuno. Nella scheda di un contatto, il valore viene svuotato quando la persona viene anonimizzata.",
  personalGroup: "Sì, come il gruppo che contiene questo campo.",
  /** In a diagram. */
  personalShort: "GDPR",
  searchable: "Trovabile nella ricerca globale",
  searchableHelp: "Ciò che si scrive con Ctrl+K viene cercato anche in questo campo.",

  addTo: (name) => `Aggiungi: ${name}`,
  addRow: "Aggiungi una riga",
  addValue: "Aggiungi un valore",
  emptyList: "Elenco ancora vuoto",

  /** Lists of types, such as those of the addresses. */
  deletedType: "Tipo eliminato",

  /** Fields that only tell the end of their values. */
  approvals: {
    title: "Da approvare",
    waitingFor: (field: string) => `Modifica in attesa: ${field}`,
    newValue: (field: string) => `${field}: nuovo valore in attesa`,
    /** After the name of a person, before the value. */
    proposes: "propone",
    oldStays: "Il vecchio valore resta in uso fino all'approvazione.",
    together: (fields: string) => `${fields} vanno insieme: la risposta vale per tutti.`,
    alone: "Lei è l'unica persona dell'azienda: può approvare la propria modifica.",
    /** Before the names of roles, or what follows. */
    approvedBy: "Può essere approvata da",
    administrator: "un amministratore",
    nobody: "Nessun altro ha questo ruolo: un amministratore può approvare, o aggiungere un ruolo.",
    emptied: "svuotare questo campo",
    aloneTitle: "Approvare la propria modifica?",
    aloneHelp: "Per ora nessun altro può farlo. La cronologia dirà che l'ha approvata da solo.",
    refuseTitle: "Rifiutare questa modifica?",
    reason: "Motivo",
    refuseHelp: (author: string) => `Il vecchio valore resta. ${author} vede il motivo.`,
    refused: (field: string, by: string | null, at: string | null) =>
      `Modifica rifiutata: ${field}${by ? `, da ${by}` : ""}${at ? `, ${at}` : ""}.`,
    alreadyAsked: "Un nuovo valore attende già un'approvazione.",
    nothing: "Niente da approvare",
    nothingHelp: "Le modifiche che può approvare appariranno qui.",
    record: "Scheda",
    change: "Modifica",
    askedBy: "Richiesta da",
    /** In the history of a record, after the name of a person. */
    history: {
      created: (field: string) => `ha richiesto una modifica da approvare: ${field}`,
      accepted: (field: string) => `ha accettato la modifica: ${field}`,
      refused: (field: string) => `ha rifiutato la modifica: ${field}`,
      withdrawn: (field: string) => `ha ritirato la sua richiesta di modifica: ${field}`,
      cancelled: (field: string) => `ha annullato la richiesta di modifica: ${field}`,
      alone: "Approvata dal suo autore, unico utente dell'azienda.",
    },
  },
  files: {
    none: "Nessuno",
    count: (count) => `${count} file`,
    notCopied: "File non copiato",
    erased: "Eliminato",
    erasedNamed: (name) => `${name} (eliminato)`,
    sent: (size, by, day) => `${size} · ${by}, ${day}`,
    open: (name) => `Apri ${name}`,
    download: "Scarica",
    downloadThis: (name) => `Scarica ${name}`,
    add: "Aggiungi un file",
    addImage: "Trascina un'immagine",
    replace: "Sostituisci il file",
    replaceImage: "Sostituisci l'immagine",
    largest: (size) => `${size} al massimo per file.`,
    order: "La prima è l'immagine della scheda. Si ordinano trascinandole.",
    earlier: (name) => `Sposta avanti ${name}`,
    later: (name) => `Sposta indietro ${name}`,
    sending: (name) => `Invio di ${name}`,
    stop: "Interrompi",
    stopThis: (name) => `Interrompi l'invio di ${name}`,
    close: (name) => `Ignora ${name}`,
    wait: "Un file è ancora in fase di invio.",
    removed: "Rimossi da meno di 30 giorni",
    putBack: "Ripristina",
    putBackThis: (name) => `Ripristina ${name}`,
  },

  masked: {
    hide: "Nascondi",
    copy: "Copia",
    copied: "Copiato.",
    /** In the history of a record, after the name of a person. */
    shown: (field: string) => `ha mostrato il campo «${field}»`,
    given: (field: string, service: string) => `ha dato il campo «${field}» a «${service}»`,
    another: (field: string) => `Nuovo valore per «${field}»`,
    kept: (now: string) => `Attualmente: ${now}. Resta se non scrive nulla.`,
    clear: "Svuota",
    cleared: "Il valore sarà cancellato al salvataggio.",
    keep: "Mantieni il valore attuale",
    unmask: "Tutti vedranno questi valori",
    unmaskHelp: "I valori di questo campo non saranno più mascherati: tutte le persone che vedono la scheda li vedranno per intero, cronologia compresa.",
    unmaskAnyway: "Non mascherare più",
  },

  /** The fields that lead to members or to teams. */
  people: {
    member: "Membro dell'azienda",
    team: "Team",
    add: "Aggiungi qualcuno",
    addTeam: "Aggiungi un team",
    search: "Cerca un nome",
    noMatch: "Nessun nome corrisponde.",
    only: (team) => `Solo le persone del team «${team}».`,
    notSeen: "Essere scelti qui non dà accesso alla scheda.",
    /** In the filter of a list. */
    me: "io",
    myTeam: "il mio team",
  },
};
export default schemas;
