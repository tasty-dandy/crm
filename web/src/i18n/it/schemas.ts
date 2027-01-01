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

  addTo: (name) => `Aggiungi: ${name}`,
  addRow: "Aggiungi una riga",
  addValue: "Aggiungi un valore",
  emptyList: "Elenco ancora vuoto",

  /** Lists of types, such as those of the addresses. */
  deletedType: "Tipo eliminato",

  /** Fields that only tell the end of their values. */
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
};
export default schemas;
