/** What a person lets applications and agents do for them. */
import type { Texts } from "../index.ts";

const access: Texts["access"] = {
  title: "Accesso API",
  intro: (tenant) =>
    `Che cosa lascia fare a un'applicazione o a un agente al Suo posto in ${tenant}. Un profilo di accesso non supera mai i Suoi permessi.`,
  mine: "I miei profili di accesso",
  create: "Nuovo profilo di accesso",
  empty: "Nessun profilo di accesso",
  emptyHelp: "Un profilo di accesso dice che cosa un'applicazione o un agente può fare al Suo posto. Non supera mai i Suoi permessi. Ne crei uno o più, e li riutilizzi.",
  example: "Esempio: Sola lettura",
  choose: "Vede solo i Suoi permessi. Deselezioni quelli che l'applicazione non deve avere.",
  missing: "«–»: non ha questo permesso, quindi non può darlo.",
  notYours: "non ha questo permesso",
  noRight: "Il Suo ruolo non Le dà ancora nessun permesso da mettere in un profilo di accesso.",
  lost: (count, rights) =>
    count === 1
      ? `Non ha più questo permesso: ${rights}. Non ha effetto, e tornerà valido se Le viene restituito.`
      : `Non ha più questi permessi: ${rights}. Non hanno effetto, e torneranno validi se Le vengono restituiti.`,
  gained: (count, rights) =>
    count === 1
      ? `Da allora ha ricevuto un nuovo permesso: ${rights}. Non è selezionato.`
      : `Da allora ha ricevuto nuovi permessi: ${rights}. Non sono selezionati.`,
  submit: "Crea il profilo di accesso",
  askDeletion: "Elimina il profilo di accesso…",
  delete: "Elimina il profilo di accesso",
  unused: "Nessuna connessione lo usa.",
  toOpen: "Per creare profili di accesso",
  connections: "Le mie connessioni",
  newKey: "Nuova chiave API",
  noConnection: "Nessuna connessione",
  noConnectionHelp: "Una chiave API permette a un'applicazione di lavorare al Suo posto, con uno dei Suoi profili di accesso. Un agente, come Claude, si collega senza chiave.",
  /** Before the link to the contract of the API. */
  forDevelopers: "Un'applicazione scritta da Lei o da un fornitore?",
  documentation: "Documentazione dell'API",
  kinds: { key: "Chiave API", agent: "Agente" },
  kind: "Tipo",
  profile: "Profilo di accesso",
  end: "Fine",
  endless: "Senza fine",
  lastCall: "Ultima chiamata",
  never: "mai",
  state: "Stato",
  states: { active: "Attiva", suspended: "Sospesa", ended: "Scaduta", cut: "Interrotta" },
  suspended: "Il Suo ruolo non Le permette più di creare una chiave API. Le Sue chiavi sono sospese, e torneranno a funzionare se questo permesso Le viene restituito.",
  usedBy: (names) =>
    `Usato da: ${names}.`,
  notUsed: "Usato da: nessuna connessione.",
  inUse: (count, names) =>
    count === 1
      ? `Una connessione usa questo profilo: ${names}. La modifica vale dalla sua prossima chiamata.`
      : `${count} connessioni usano questo profilo: ${names}. La modifica vale dalla loro prossima chiamata.`,
  successor: (count) =>
    count === 1 ? "Una connessione lo usa. Quale profilo lo sostituisce?" : `${count} connessioni lo usano. Quale profilo lo sostituisce?`,
  profileFirst: "Inizi da un profilo di accesso",
  profileFirstHelp: "Dice che cosa potrà fare la chiave. Poi tornerà alla chiave.",
  keyExample: "Esempio: Sito web",
  keyName: "Il nome dell'applicazione che la usa. Appare nella cronologia delle schede.",
  ends: { days: "Tra 90 giorni", year: "Tra 1 anno", date: "In una data", never: "Senza fine" },
  lastDay: "Ultimo giorno",
  until: (day) =>
    `Funzionerà fino al ${day} incluso.`,
  endlessHelp: "Funzionerà finché non la interrompe.",
  createKey: "Crea la chiave",
  ready: "La Sua chiave è pronta",
  copyNow: "La copi ora: non sarà mai più mostrata.",
  key: "Chiave API",
  copiedKey: "Ho copiato la chiave",
  leavingKey: "Questa chiave non sarà mai più mostrata. Se non l'ha copiata, dovrà crearne un'altra.",
  stay: "Resta",
  askCut: "Interrompi…",
  cutOne: (name) =>
    `Interrompi «${name}»`,
  cutTitle: (name) =>
    `Interrompere «${name}»?`,
  cutHelp: "Le sue chiamate saranno rifiutate subito. Una connessione interrotta non si ripristina: occorrerà creare una nuova chiave.",
  cut: "Interrompi la connessione",
};

export default access;
