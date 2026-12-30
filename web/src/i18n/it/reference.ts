/** The records that a module brings with it. */
import { plural } from "../words.ts";
import type { Texts } from "../index.ts";

const reference: Texts["reference"] = {
  structure: "Struttura",
  title: "Dati di riferimento",
  one: "Dato di riferimento",
  add: "Aggiungi un dato",
  added: "Il dato è stato aggiunto. La sua scheda è già nell'elenco di questo ambiente.",
  intro: "Queste schede fanno parte del modulo. Arrivano in produzione con esso.",
  empty: "Nessuno. Questo oggetto arriverà vuoto in produzione.",
  remove: "Togli dal modulo",
  removeTitle: (name: string) => `Togliere «${name}» dal modulo?`,
  removeHelp: "Non sarà più consegnato. La scheda già in produzione vi rimane.",
  removed: (name: string) => `«${name}» non fa più parte del modulo. La sua scheda resta nell'elenco.`,
  elsewhere: "Un dato di riferimento si aggiunge e si modifica in un ambiente di prova, poi si applica in produzione con il suo modulo.",

  /** In the list of the records. */
  stays: "le schede create o modificate qui non passano in produzione.",
  origin: "Origine",
  module: "Modulo",
  changedInTest: "Modificata in prova",
  test: "Prova",

  /** On the page of a record. */
  deliveredBy: (module: string) => `Scheda consegnata dal modulo «${module}».`,
  changed: "Ha modificato questa scheda.",
  changedInCopy: "Questa scheda è stata modificata qui, in prova.",
  ofModule: "Nel modulo:",
  takeBack: "Riprendi la versione del modulo",
  notBack: "Una nuova versione del modulo non la fa tornare.",

  /** Before a version is applied. */
  arriving: "Schede consegnate dai moduli",
  addedCount: (count: number) => plural(count, "aggiunta", "aggiunte"),
  corrected: (count: number) => plural(count, "corretta", "corrette"),
  kept: (count: number) => plural(count, "mantenuta, perché Lei l'ha modificata", "mantenute, perché Lei le ha modificate"),
  others: (count: number) => `e ${plural(count, "altra", "altre")}`,
  formerly: (name: string) => `prima: ${name}`,
  testStays: (name: string) => `Le schede di prova restano in «${name}».`,
};

export default reference;
