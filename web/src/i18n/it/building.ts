/** Building widgets in « Modules », apart from the pages they go on. */
import type { Texts } from "../index.ts";
import { number, plural } from "../words.ts";

const building: Texts["building"] = {
  title: "Widget",
  itsWidgets: "I suoi widget",
  create: "Nuovo widget",
  toEdit: "Per creare widget",
  intro:
    "Un widget mostra dati su una scheda o una pagina. Scelga la sua forma, il suo oggetto, poi ciò che mostra.",
  chooseForm: "Scelga una forma.",
  example: {
    label: "Esempio di widget",
    note: "Esempio con dati inventati. L'oggetto e ciò che mostra si scelgono dopo.",
    titles: {
      button: "Richiedere un'installazione",
      number: "Nuove trattative",
      details: "In breve",
      list: "Trattative in corso",
      table: "Trattative da seguire",
      bars: "Importo per fase",
      timeline: "Ultime attività",
      rail: "Avanzamento",
      step_times: "Tempo per fase",
    },
    detail: "questo mese",
    labels: { customer: "Cliente", amount: "Importo", date: "Firma prevista", city: "Città", step: "Fase", average: "In media", longest: "La più lunga" },
    cities: ["Torino", "Bologna", "Verona"],
    deals: ["Ristrutturazione della sede", "Contratto annuale", "Ampliamento del sito"],
    steps: ["Da qualificare", "Proposta", "Negoziazione", "Firma"],
    events: ["Chiamata", "Appuntamento", "Proposta inviata"],
  },
  previous: "Indietro",
  objectHelp: "Non sceglie ancora la scheda: lo stesso widget potrà servire su più schede.",
  reachable: (page) => `Ci sono solo gli oggetti collegati, per: ${page}.`,
  addedBy: (tenant) => `Widget aggiunto da ${tenant}`,
  previewWith: "Anteprima con",
  noPreview: "L'anteprima richiede il diritto di creare widget.",
  placed: "Dove si trova",
  nowhere: "Non è su nessuna scheda.",
  submit: "Creare il widget",
  created: "Il widget è stato creato. Lo metta su una scheda con «Personalizzare la scheda».",
  createAndReturn: "Creare e tornare alla scheda",
  saveAndReturn: "Salvare e tornare alla scheda",
  comeBack: (from) => `Una volta creato, questo widget sarà aggiunto in «${from}».`,
  saved: "Modifiche salvate.",
  everywhere: (name) => `Cambiare «${name}» ovunque?`,
  allChange: (count) => `È su ${number(count)} schede. Cambieranno tutte:`,
  changeAll: (count) =>
    count === 2 ? "Cambiare le due schede" : `Cambiare le ${number(count)} schede`,
  changedBy: (name) => `${name ?? "Qualcuno"} ha appena cambiato questo widget`,
  placedOn: "Queste schede lo mostrano:",
  removeFirst: "Lo tolga prima da queste schede.",
  added: (name, section) => `«${name}» è stato aggiunto in «${section}».`,
  change: "Cambiare ciò che mostra, in «Moduli»",

  /** Those of a module of the company, and what a version of it brings. */
  ofModule: (module) => `Widget del modulo «${module}»`,
  whichHelp: "Un widget sta nel modulo del suo oggetto.",
  chooseModule: "Scelga un modulo.",
  changedHere: "Ha cambiato questo widget.",
  takenBack: "Il widget ha ripreso la versione del modulo.",
  screenOfModule: "La sua disposizione è consegnata con il modulo. L'azienda può cambiarla in seguito.",
  arriving: "Widget consegnati dai moduli",
  arrives: (module, count) =>
    `Il modulo «${module}» arriva con ${plural(count, "widget", "widget")}.`,
  corrects: (module, count) =>
    `Il modulo «${module}» corregge ${plural(count, "widget", "widget")}.`,
  alreadyPlaced: "Già collocato",
  toPlace: "Da collocare",
  on: (name, pages) => `${name}, su: ${pages}`,
  toPlaceHelp: "Un widget consegnato non si colloca mai da solo. Lo aggiunga con «Personalizzare la scheda».",
};

export default building;
