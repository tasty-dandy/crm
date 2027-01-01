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

  askDeletion: "Eliminare il servizio…",
  delete: "Eliminare il servizio",
  deletes: "I suoi metodi esposti e i suoi contrassegni GDPR saranno eliminati con esso. Non si potrà tornare indietro.",
};
