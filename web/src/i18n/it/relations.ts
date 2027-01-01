/** What relates two records of any objects, and its types. */
import { plural } from "../words.ts";

export default {
  title: "Relazioni",
  type: "Tipo di relazione",
  types: "Tipi di relazione",
  typesOf: (module: string) => `Tipi di relazione del modulo «${module}»`,
  newType: "Nuovo tipo di relazione",
  seeAll: "Vedere tutti i tipi",
  none: "Nessun tipo di relazione.",
  intro: "Una relazione collega due schede, dello stesso oggetto o no: «Portato da», «Partner di». Si aggiunge anche in produzione.",
  /** In the production, where the other settings cannot be changed. */
  inProduction: "Gli oggetti, le pagine e le automazioni si modificano in una copia. I tipi di relazione si modificano qui.",
  between: "Tra",
  /** In the table of the types. */
  oneWay: "In un senso",
  otherWay: "Nell'altro",
  usage: "Utilizzata",
  never: "mai",
  used: (count: number) => plural(count, "volta", "volte"),
  usedHelp: (times: string) => `Utilizzato ${times}: si archivia, e i suoi oggetti non cambiano più.`,
  /** Its relations were all removed. */
  usedBefore: "non più",
  usedBeforeHelp: "È già servito: si archivia, e i suoi oggetti non cambiano più.",
  neverUsed: "Mai utilizzato: si può ancora cambiare tutto, o eliminarlo.",
  archivedType: "Archiviato: le sue relazioni restano visibili, e nessuno ne aggiunge.",
  archived: "Archiviato",
  deleteType: "Eliminare il tipo",
  one: "Una sola",
  many: "Diverse",
  noCondition: "Nessuna condizione",
  /** What « one » or « several » means for these objects. */
  can: (from: string, to: string, several: boolean) =>
    several
      ? `Una scheda «${from}» può essere collegata a diverse schede «${to}».`
      : `Una scheda «${from}» è collegata a una sola scheda «${to}».`,
  /** On the page of a record. */
  relation: "Relazione",
  record: "Scheda",
  middle: "Al centro",
  relate: "Collega a una scheda",
  empty: "Nessuna relazione.",
  /** One of the two records no longer meets what the type asks. */
  offGuard: "Fuori condizioni",
  offGuardHelp: "«Fuori condizioni»: una delle due schede non soddisfa più la condizione della relazione. La relazione resta.",
  which: "Quale relazione",
  noneOffered: "Nessuna relazione è possibile per questa scheda.",
  whichRecord: "Quale scheda",
  search: "Cercare per nome",
  noMatch: "Nessuna scheda corrisponde.",
  onlyThose: (guard: string) => `Sono proposte solo le schede che soddisfano «${guard}».`,
  submit: "Collega",
  removing: "Rimuovere la relazione?",
  /** Ended by a full stop, then by what its history keeps. */
  noLonger: (relation: string, record: string) => `${relation}: ${record}. Le due schede restano`,
  middleArchived: (object: string) => `La scheda «${object}» che l'accompagna sarà archiviata.`,

  /** In the history, after the name of who did it. */
  did: {
    added: (name: string | null) => (name ? `ha aggiunto una relazione «${name}»` : "ha aggiunto una relazione"),
    changed: (name: string | null) => (name ? `ha modificato la relazione «${name}»` : "ha modificato una relazione"),
    removed: (name: string | null) => (name ? `ha rimosso la relazione «${name}»` : "ha rimosso una relazione"),
  },
  /** Where a version is put in production. */
  replaces: "Questo tipo di relazione esiste già in produzione: viene sostituito, e le sue relazioni restano.",
};
