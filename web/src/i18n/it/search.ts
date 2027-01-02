/** The search of the whole CRM. */
import { number, plural } from "../words.ts";
import type { Texts } from "../index.ts";

const search: Texts["search"] = {
  open: "Cerca",
  title: "Cerca nel CRM",
  placeholder: "Cercare una scheda o una schermata",
  close: "Chiudi la ricerca",
  all: "Tutto",
  screen: "Schermata",
  screens: "Schermate",
  filters: "Tipi di risultati",
  results: "Risultati",
  /** Only said to who hears the page. */
  count: (count) => (count === 0 ? "Nessun risultato" : plural(count, "risultato", "risultati")),
  recent: "Aperte di recente",
  /** Nothing was opened yet, and nothing is typed. */
  start: "Digiti un nome, un'e-mail o un numero.",
  none: (text) => `Niente corrisponde a «${text}».`,
  noneHelp: "Controlli l'ortografia o provi con meno parole.",
  /** No field was chosen in the company. */
  unset: "Nessuna scheda può ancora essere trovata.",
  unsetHelp: "Un amministratore deve selezionare dei campi in Moduli. Le schermate, invece, si trovano già.",
  partial: "La ricerca è ancora in preparazione: potrebbero mancare dei risultati.",
  range: (from, to, total) =>
    `${number(from)} a ${number(to)} di ${number(total)}`,
  pages: "Pagine di risultati",
  page: (page) => `Pagina ${number(page)}`,
  previous: "Pagina precedente",
  next: "Pagina successiva",
  preview: "Anteprima",
  changed: "Modificata",
  openRecord: "Apri la scheda",
  openScreen: "Apri la schermata",
  /** As written on the keyboard. */
  enter: "Invio",
  escape: "Esc",
  keys: {
    choose: "scegliere, l'anteprima segue",
    pageUp: "Pag ↑",
    pageDown: "Pag ↓",
    turn: "cambiare pagina",
    open: "aprire",
    close: "chiudere",
  },
};
export default search;
