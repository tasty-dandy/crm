import type { Texts } from "../index.ts";

const modules: Texts["modules"] = {
  add: "Nuovo modulo",
  create: "Crea il modulo",
  created: "Il modulo è stato creato.",
  oneOf: (tenant) => `Modulo di ${tenant}`,
  testEnvironment: (name) => `Ambiente di prova «${name}»`,
  description: "Descrizione",
  descriptionIn: (language) => `Descrizione (${language})`,

  needs: "Ha bisogno di",
  needsHelp: "Potrà usare solo gli oggetti, le liste e le forme dei moduli selezionati.",
  neededBy: "Serve a",
  none: "Nessun modulo",
  noObjectYet: "Nessun oggetto",

  empty: "Questo modulo non ha ancora oggetti.",
  emptyHelp: "Un oggetto ha la sua pagina e il suo elenco, come un'azienda.",

  newObject: "Nuovo oggetto",
  addObject: "Aggiungi un oggetto",
  createObject: "Crea l'oggetto",
  objectCreated: "L'oggetto è stato creato. Lo vede solo l'amministratore, che può aprirlo ai ruoli che sceglie.",
  seeRecords: "Vedi le schede",
  plural: "Al plurale",
  pluralIn: (language) => `${language}, al plurale`,
  supplied: "Fornito dal CRM",
  suppliedFields: "Nome, responsabile, date di creazione e di modifica",
  functions: "Funzioni",
  suppliedFunctions: "Pagina, elenco, archiviazione, cronologia",
  listsHelp: "Gli elenchi di questo modulo e quelli dei moduli selezionati in «Ha bisogno di».",

  toEdit: "Per creare o modificare un modulo",
  elsewhere: "Un modulo si crea e si modifica in un ambiente di prova, poi si applica in produzione.",
  notOpen: "Per creare o modificare un modulo, inizi a modificare le impostazioni di questo ambiente.",
};
export default modules;
