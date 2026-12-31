/** The pages that a company makes in its modules, from no record. */
import type { Texts } from "../index.ts";
import { number } from "../words.ts";

const pages: Texts["pages"] = {
  itsPages: "Le sue pagine",
  none: "Nessuna pagina.",
  add: "Nuova pagina",
  /** Beside those that the CRM supplies. */
  madeInModules: (company) => `Una nuova pagina si crea in un modulo di ${company}.`,
  create: "Creare la pagina",
  created: "La pagina è stata creata. Aggiunga una sezione, poi dei widget.",
  intro: "Una pagina riunisce dei widget. Poi la compone e sceglie chi la vede.",
  atFirst: "All'inizio, solo l'amministratore la vede.",
  inModule: (module) => `Modulo «${module}»`,
  of: (module) => `Pagina del modulo «${module}»`,
  titled: (name) => `Pagina «${name}»`,
  see: "Vedere la pagina",
  compose: "Comporre la pagina",
  menu: "Menu di sinistra",
  inMenu: "Mostrarla",
  follows: "Posizionata dopo",
  last: "Alla fine",
  shows: "Cosa mostra",
  kinds: {
    widgets: "Dei widget",
    list: "Un elenco di schede",
    title: "Niente: un titolo del menu",
  },
  listOf: (records) => `L'elenco «${records}»`,
  listHelp:
    "Le schede vi si cercano, si ordinano, si filtrano e si creano. Ognuno vede solo quelle a cui ha diritto.",
  titleHelp: "Un titolo raggruppa altre pagine sotto di sé, nel menu. Non si apre.",
  titleOf: (module) => `Titolo del menu, modulo «${module}»`,
  createdList: "La pagina è stata creata. Scelga chi la vede.",
  createdTitle:
    "Il titolo è stato creato. Per mettere una pagina sotto, la apra e scelga «Posizionata sotto».",
  under: "Posizionata sotto",
  underHelp: "Una voce del menu o un titolo. Un titolo si crea con «Nuova pagina».",
  firstLevel: "Niente: al primo livello",
  holds: "Altre pagine sono posizionate sotto questa: resta al primo livello.",
  set: "Impostare la pagina",
  back: "Indietro",
  link: "Link",
  linkTo: "Link a una pagina",
  linkedTo: (page) => `Link a «${page}»`,
  target: "Pagina aperta",
  chooseTarget: "Scelga una pagina.",
  linkText: "Testo del link",
  linkTextHelp: "Vuoto: il nome della pagina.",
  goneTarget: "Questa pagina non esiste più.",
  deleteTitle: "Eliminare il titolo",
  titleGoes: "Le pagine posizionate sotto tornano al primo livello del menu.",
  recordsStay: "Le schede restano.",
  seenBy: "Chi la vede",
  seenByHelp: "Ognuno vede solo le schede a cui ha diritto.",
  administrator: "Vede tutte le pagine.",
  member: "Questo ruolo non cambia mai.",
  which: "Quali",
  everyRecord: "Tutte: questa pagina non parte da una scheda.",
  empty: "Questa pagina è vuota.",
  nothingForYou: "Non ha accesso a nessuno dei dati di questa pagina.",
  elsewhere:
    "Una pagina si compone in un ambiente di prova, poi si applica in produzione con il suo modulo.",
  notOpened: "Il Suo ruolo non dà accesso a questa pagina.",
  delete: "Eliminare la pagina",
  deleted: (name) => `La pagina «${name}» è stata eliminata.`,
  deleteInMenu: (roles, count) =>
    count > 1 ? `Lascia il menu dei ruoli ${roles}.` : `Lascia il menu del ruolo ${roles}.`,
  deleteHidden: (roles, count) =>
    count > 1 ? `I ruoli ${roles} non la vedranno più.` : `Il ruolo ${roles} non la vedrà più.`,
  widgetsStay: "I suoi widget restano nel modulo.",
  createAndReturn: "Creare e tornare alla pagina",
  saveAndReturn: "Salvare e tornare alla pagina",

  arrange: {
    leavingLoses: "Le Sue modifiche alla pagina andranno perse.",
    changedBy: (name) => `${name ?? "Qualcuno"} ha appena cambiato questa pagina`,
    nameHelp: "Il nome non si vede sulla pagina.",
    directly: "Direttamente sulla pagina",
    emptySection: "Sezione vuota: non si vede sulla pagina.",
    emptyTab: "Linguetta vuota: non si vede sulla pagina.",
    movedOnScreen: (name, place, count) =>
      `«${name}»: posto ${number(place)} di ${number(count)} sulla pagina.`,
    removingHelp: (names, count) =>
      count > 1
        ? `${names} lasciano questa pagina. Restano in «Aggiungere un widget».`
        : `${names} lascia questa pagina. Resta in «Aggiungere un widget».`,
    noneSet:
      "Per ora nessun widget va qui. Sono proposti solo quelli di questo modulo e dei moduli selezionati in «Ha bisogno di».",
    addHere: "Aggiungere alla pagina",
  },
};
export default pages;
