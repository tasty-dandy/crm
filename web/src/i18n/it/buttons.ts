import type { Texts } from "../index.ts";

const texts: Texts["buttons"] = {
  confirmation: "Conferma",
  /** With the roles too, at a step of a workflow. */
  rules: "Conferma e diritti",
  confirm: "Chiedere «È sicuro?»",
  confirmHelp: "Non succede nulla finché la persona non conferma.",
  confirmWithFields: "Questo pulsante apre già una finestra per i suoi campi: la domanda appare lì. Non c'è una seconda finestra.",
  question: "Domanda (facoltativa)",
  who: "Chi può fare clic",
  whoHelp: "Senza ruoli selezionati, tutti quelli che possono modificare la scheda. Con ruoli selezionati, solo loro, anche se non possono modificarla. Bisogna sempre poter vedere la scheda. Un amministratore può sempre fare clic.",
  unknownRole: "Ruolo sconosciuto qui",
  unknownRoleHelp: "Non esiste in questo ambiente. Lo deselezioni, oppure crei il ruolo voluto e lo selezioni.",

  sure: "È sicuro?",
  done: "Fatto.",

  does: "Che cosa attiva",
  event: "Evento",
  noEvent: "Nessun evento qui. Ne crei uno nel suo modulo, o in un modulo di cui ha bisogno.",
  condition: "Solo se",
  noCondition: "Sempre",
  otherwise: "Altrimenti, mostrare",
  values: "Che cosa trasmette l'evento",
  valuesHelp: "La scheda mostrata e la persona che fa clic sono sempre trasmesse.",
  noFields: "La scheda mostrata e la persona che fa clic. Questo evento non ha altri campi.",
  modes: {
    empty: "Lasciare vuoto",
    ask: "Chiedere alla persona",
    constant: "Valore fisso",
    copy: "Copiato da una scheda",
    text: "Testo da comporre",
  },
  askedThen: "Una finestra lo chiederà al momento del clic.",
  leftEmpty: "L'evento partirà senza questo campo.",
  effect: "Il suo unico effetto",
  sends: (event) => `Attiva l'evento «${event}».`,
  changesNothing: "Non modifica nulla nella scheda.",
  workflow: (name) => `Workflow «${name}»`,
  automation: (name) => `Automatismo «${name}»`,
  starts: "avvio",
  atStep: (step) => `fase «${step}»`,
  unheard: "Per ora nulla ascolta questo evento. Il pulsante funziona lo stesso: il clic si vede nella cronologia della scheda.",

  asks: "Campi richiesti",
  roles: (count) => (count === 1 ? "1 ruolo" : `${count} ruoli`),
};
export default texts;
