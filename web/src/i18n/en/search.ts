/** The search of the whole CRM. */
import { number, plural } from "../words.ts";
import type { Texts } from "../index.ts";

const search: Texts["search"] = {
  open: "Search",
  title: "Search the CRM",
  placeholder: "Search for a record or a screen",
  close: "Close the search",
  all: "All",
  screen: "Screen",
  screens: "Screens",
  filters: "Types of results",
  results: "Results",
  /** Only said to who hears the page. */
  count: (count) => (count === 0 ? "No results" : plural(count, "result", "results")),
  recent: "Recently opened",
  /** Nothing was opened yet, and nothing is typed. */
  start: "Type a name, an e-mail or a number.",
  none: (text) => `Nothing matches “${text}”.`,
  noneHelp: "Check the spelling, or try fewer words.",
  /** No field was chosen in the company. */
  unset: "No record can be found yet.",
  unsetHelp: "An administrator has to tick fields in Modules. Screens can already be found.",
  partial: "The search is still being prepared: some results may be missing.",
  range: (from, to, total) =>
    `${number(from)} to ${number(to)} of ${number(total)}`,
  pages: "Pages of results",
  page: (page) => `Page ${number(page)}`,
  previous: "Previous page",
  next: "Next page",
  preview: "Preview",
  changed: "Changed",
  openRecord: "Open the record",
  openScreen: "Open the screen",
  /** As written on the keyboard. */
  enter: "Enter",
  escape: "Esc",
  keys: {
    choose: "choose, the preview follows",
    pageUp: "Page ↑",
    pageDown: "Page ↓",
    turn: "change page",
    open: "open",
    close: "close",
  },
};
export default search;
