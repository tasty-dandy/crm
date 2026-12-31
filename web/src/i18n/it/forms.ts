/** The forms that a tenant writes in a module, in TypeScript. */
import type { Texts } from "../index.ts";
import { enumeration, number } from "../words.ts";

const forms: Texts["forms"] = {
  itsForms: "Le sue forme, con codice",
  none: "Nessuna forma.",
  create: "Nuova forma",
  kind: (module) =>
    `Forma del modulo «${module}»`,
  toEdit: "Per scrivere forme",
  intro: "Una forma disegna un widget con il proprio codice, in un riquadro separato.",
  code: (name) =>
    `Codice di ${name}`,
  files: "File",
  drop: "Aggiungere un file",
  dropHelp: "Un file .ts, .js o .mjs scritto altrove. Una libreria si mette accanto: niente viene da internet.",
  notCode: (names) =>
    `Non è un file .ts, .js o .mjs: ${names}.`,
  replace: (name) =>
    `Sostituire il codice di «${name}»?`,
  replaceHelp: "C'è già del codice. Se viene sostituito, ciò che non è salvato va perso.",
  replaceConfirm: "Sostituire il codice",
  beside: (name) =>
    `Aggiungere «${name}» accanto`,
  besideHelp: (name) =>
    `Accanto, il codice lo usa con import … from "./${name}".`,
  line: (line, text) =>
    `Riga ${number(line)}: ${text}`,
  preview: "Anteprima con dati reali dell'ambiente di prova",
  previewObject: "Schede mostrate",
  toFill: "Uno spazio obbligatorio non ha niente da mostrare con questo oggetto: ne scelga un altro.",
  changeCode:
    "Cambiare il codice significa creare una nuova versione del modulo, in un ambiente di test.",
  places: "I suoi spazi",
  place: (name) =>
    `Spazio «${name}»`,
  newPlace: "Nuovo spazio",
  addPlace: "Aggiungere uno spazio",
  placeKey: "Nome nel codice",
  placeType: "Riceve",
  types: {
    text: "Testo",
    number: "Numero",
    date: "Data",
    boolean: "Sì o no",
  },
  required: "Obbligatorio",
  removePlace: "Togliere questo spazio",
  rights: "Cosa può fare",
  rightNames: {
    open: "Aprire una scheda",
    create: "Creare una scheda",
    position: "Leggere la posizione del dispositivo",
  },
  never: "Sempre vietato: andare su internet, leggere il resto della pagina, usare la Sua connessione.",
  submit: "Creare la forma",
  created: "La forma è stata creata. È nell'elenco «Forma» dei widget.",
  saved: "Modifiche salvate.",
  toFix: "Corregga ciò che è in rosso.",
  delete: "Eliminare la forma",
  unused: "Nessun widget la usa.",
  concerned: "Alcuni widget sono coinvolti",
  concernedHelp: "Ciò che mostravano in uno spazio tolto o cambiato scompare. Un nuovo spazio obbligatorio resta da riempire.",
  saveAnyway: "Salvare comunque",
  changedBy: (name) =>
    `${name ?? "Qualcuno"} ha appena cambiato questa forma`,
  stuck: "Questo widget non risponde più.",
  failed: "Questo widget ha incontrato un errore.",
  unknownPlace: (place, places) =>
    `Lo spazio «${place}» non esiste. ${places.length > 1 ? "Gli spazi sono" : "Lo spazio è"} ${enumeration(places.map((one) => `«${one}»`))}.`,
  drawsNothing: "Il codice non dà nessun disegno a «widget».",
  refused: (action) =>
    `Azione rifiutata: ${action}. La spunti in «Cosa può fare» se la forma ne ha bisogno.`,
  allowed: (action) =>
    `Azione autorizzata: ${action}. L'anteprima non lascia questa pagina.`,
  noPosition: "La posizione del dispositivo non è disponibile.",
  contains: (module) =>
    `Il modulo «${module}» contiene codice.`,
  containsHelp: "Funzionerà in produzione solo se Lei lo accetta, e finché nessuno lo cambia.",
  can: "Può:",
  canNothing: "Mostra soltanto i suoi dati.",
  seeCode: "Vedere il codice",
  seeChanges: "Vedere cosa cambia",
  hideCode: "Nascondere il codice",
  asksMore: (actions) =>
    `Nuovo: chiede anche di ${actions}.`,
  accept: "Accetto questo codice e ciò che può fare",
  toAccept: "Accetti ogni codice prima di metterlo in produzione.",
  unchangedLines: (count) =>
    `${count} righe senza modifiche`,
  removed: (name) =>
    `File tolto: ${name}`,
};

export default forms;
