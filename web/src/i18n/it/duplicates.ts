/** The rules that refuse the same record twice, and the archived records like a new one. */
import { number, plural } from "../words.ts";

export default {
  /** Group of the rules in the grid of an object. */
  title: "Duplicati",
  kind: (table: string) => `Regola sui duplicati di «${table}»`,
  add: "Nuova regola sui duplicati",
  create: "Crea la regola",
  created: (name: string) => `La regola «${name}» è stata creata.`,
  delete: "Elimina la regola",
  deleted: (name: string) => `La regola «${name}» è stata eliminata.`,
  deleting: "I duplicati saranno di nuovo possibili. Nessuna scheda cambia.",
  together: "Campi confrontati insieme",
  togetherHelp: "Un campo vuoto non viene mai confrontato.",
  /** Name of each line, from 1. */
  field: (index: number) => `Campo ${index}`,
  addField: "Aggiungi un campo",
  removeField: "Togli questo campo",
  comparison: "Confronto",
  ifDuplicate: "Se è un duplicato",
  refused: "La scheda viene rifiutata",
  /** Of a rule about the rows of a linked table. */
  shared: "Due schede non potranno più condividere lo stesso valore.",
  sharedEmail: "Due contatti non potranno più condividere un'e-mail, come contatto@azienda.it.",
  /** What the rule finds among the records there are. */
  today: "Oggi",
  found: "Duplicati",
  chooseFirst: "Scelga prima i campi.",
  none: (records: number) => `Nessun duplicato su ${plural(records, "scheda", "schede")}.`,
  some: (count: number) => `${plural(count, "scheda è duplicata", "schede sono duplicate")}.`,
  correct: "Le corregga prima. Lo stesso controllo avviene prima di passare in produzione.",
  /** Above what goes to the production. */
  correctThere: "Le corregga prima in produzione.",
  /** After the names of the others. */
  hidden: (count: number) => `${plural(count, "scheda", "schede")} che Lei non vede`,
  more: "Sono mostrate solo le prime.",
  open: "Apri questa scheda",
  /** A new record is the same as one that was archived. */
  archived: "Esiste già una scheda archiviata",
  /** After its name. */
  archivedOn: (day: string, by: string | null) => `archiviata il ${day}${by ? ` da ${by}` : ""}`,
  same: (fields: string) => `Stesso valore: ${fields}`,
  which: "Quale?",
  anyway: "Crea comunque",
  copy: "Copia i suoi dati",
  restore: "Ripristinala",
  anywayHelp: "Una nuova scheda, senza legame con la vecchia.",
  copyHelp: "Quanto ha scritto viene completato con i suoi dati. Lei controlla, poi salva una nuova scheda.",
  restoreHelp: "La vecchia scheda torna, con la sua cronologia. Quanto ha scritto viene abbandonato.",
  abandon: "Ripristinare la vecchia scheda?",
  abandonHelp: "Quanto ha scritto qui andrà perso.",
  copied: (name: string) => `Completato con «${name}». Controlli, poi salvi: verrà creata una nuova scheda.`,
  along: (what: string) => `Verrà copiato anche: ${what}.`,
  leftOut: (what: string) => `Non copiato, perché questa scelta non esiste più: ${what}.`,
  notRestored: "Questa scheda non può essere ripristinata.",
  /** In a history, before the name of the record. */
  twin: "Scheda archiviata identica",
  /** A field of a rule can also be only alike: then the rule tells people, and refuses nothing. */
  alike: {
    warned: "Si avvisa",
    warnedHelp: "Una somiglianza può sbagliare: non rifiuta mai nulla.",
    /** What the rule finds among the records there are. */
    found: "Somiglianze",
    some: (count: number, more: boolean, records: number) => `${plural(count, "somiglianza", "somiglianze")}${more ? " o più" : ""} su ${plural(records, "scheda", "schede")}.`,
    none: (records: number) => `Nessuna somiglianza su ${plural(records, "scheda", "schede")}.`,
    among: (count: number) => `Qui si guardano solo le ultime ${number(count)} schede. La regola vale per tutte.`,
    record: "Scheda",
    looksLike: "Somiglia a",
    /** Before a record that looks like others is saved. */
    title: (several: boolean): string => (several ? "Alcune schede somigliano alla Sua" : "Una scheda somiglia alla Sua"),
    help: "È la stessa? Non è ancora stato salvato nulla.",
    archived: "archiviata",
    open: "Apri",
    openBeside: (name: string) => `Apri «${name}» in una nuova scheda del browser`,
    back: "Torna a quanto ho scritto",
    save: "Salva comunque",
    /** In a history, before the name of the record. */
    made: "Scheda simile",
  },
};
