/** The search of the whole CRM. */
import { number, plural } from "../words.ts";
import type { Texts } from "../index.ts";

const search: Texts["search"] = {
  open: "Suchen",
  title: "Im CRM suchen",
  placeholder: "Eintrag oder Seite suchen",
  close: "Suche schließen",
  all: "Alle",
  screen: "Seite",
  screens: "Seiten",
  filters: "Arten von Ergebnissen",
  results: "Ergebnisse",
  /** Only said to who hears the page. */
  count: (count) => (count === 0 ? "Keine Ergebnisse" : plural(count, "Ergebnis", "Ergebnisse")),
  recent: "Zuletzt geöffnet",
  /** Nothing was opened yet, and nothing is typed. */
  start: "Geben Sie einen Namen, eine E-Mail-Adresse oder eine Nummer ein.",
  none: (text) => `Nichts entspricht „${text}“.`,
  noneHelp: "Prüfen Sie die Schreibweise, oder versuchen Sie es mit weniger Wörtern.",
  /** No field was chosen in the company. */
  unset: "Noch kann kein Eintrag gefunden werden.",
  unsetHelp: "Ein Administrator muss unter Module Felder ankreuzen. Seiten werden schon gefunden.",
  partial: "Die Suche wird noch vorbereitet: Es können Ergebnisse fehlen.",
  range: (from, to, total) =>
    `${number(from)} bis ${number(to)} von ${number(total)}`,
  pages: "Ergebnisseiten",
  page: (page) => `Seite ${number(page)}`,
  previous: "Vorherige Seite",
  next: "Nächste Seite",
  preview: "Vorschau",
  changed: "Geändert",
  openRecord: "Eintrag öffnen",
  openScreen: "Seite öffnen",
  /** As written on the keyboard. */
  enter: "Eingabe",
  escape: "Esc",
  keys: {
    choose: "auswählen, die Vorschau folgt",
    pageUp: "Bild ↑",
    pageDown: "Bild ↓",
    turn: "blättern",
    open: "öffnen",
    close: "schließen",
  },
};
export default search;
