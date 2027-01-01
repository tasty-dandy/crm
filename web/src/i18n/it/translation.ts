/** The names proposed in English, for the whole CRM. */
import type { Texts } from "../index.ts";

const translation: Texts["translation"] = {
  title: "Traduzione",
  intro: "Quando qualcuno crea un modulo, un oggetto, un campo o una pagina, il CRM propone il nome in inglese. Lo traduce DeepL.",
  sent: "Solo questi nomi vanno a DeepL, mai il contenuto delle schede.",
  off: "Nessuna chiave: i nomi in inglese si scrivono a mano.",
  on: "La traduzione è attiva.",
  since: (when) => `Chiave inserita: ${when}`,
  used: (used, limit) => `${used} caratteri usati su ${limit} in questo periodo.`,
  full: "La quota di DeepL è esaurita: fino al prossimo periodo i nomi si scrivono a mano.",
  failing: "La traduzione al momento non funziona.",
  key: "Chiave DeepL",
  newKey: "Nuova chiave DeepL",
  keyHelp: "Nel tuo account DeepL, pagina delle chiavi API. Il CRM la prova, la cifra e non la mostra più.",
  save: "Salva la chiave",
  saved: "Chiave salvata.",
  remove: "Rimuovi la chiave",
  removeTitle: "Rimuovere la chiave DeepL?",
  removeHelp: "I nomi in inglese si scriveranno a mano, in tutte le aziende.",
};
export default translation;
