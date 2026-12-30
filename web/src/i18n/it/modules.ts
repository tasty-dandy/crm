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
  needsHelp: "Potrà usare solo gli oggetti dei moduli selezionati.",
  neededBy: "Serve a",
  none: "Nessun modulo",
  noObjectYet: "Nessun oggetto",

  empty: "Questo modulo non ha ancora oggetti.",
  emptyHelp: "Un oggetto ha la sua pagina e il suo elenco, come un account.",

  toEdit: "Per creare o modificare un modulo",
  elsewhere: "Un modulo si crea e si modifica in un ambiente di prova, poi si applica in produzione.",
  notOpen: "Per creare o modificare un modulo, inizi a modificare le impostazioni di questo ambiente.",
};
export default modules;
