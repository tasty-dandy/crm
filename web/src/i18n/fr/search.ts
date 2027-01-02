/** The search of the whole CRM. */
import { number, plural } from "../words.ts";

export default {
  open: "Rechercher",
  title: "Rechercher dans le CRM",
  placeholder: "Rechercher une fiche ou un écran",
  close: "Fermer la recherche",
  all: "Tout",
  screen: "Écran",
  screens: "Écrans",
  filters: "Types de résultats",
  results: "Résultats",
  /** Only said to who hears the page. */
  count: (count: number) => (count === 0 ? "Aucun résultat" : plural(count, "résultat", "résultats")),
  recent: "Ouvertes récemment",
  /** Nothing was opened yet, and nothing is typed. */
  start: "Tapez un nom, un e-mail ou un numéro.",
  none: (text: string) => `Rien ne correspond à « ${text} ».`,
  noneHelp: "Vérifiez l'orthographe, ou essayez avec moins de mots.",
  /** No field was chosen in the company. */
  unset: "Aucune fiche n'est encore trouvable.",
  unsetHelp: "Un administrateur doit cocher des champs dans Modules. Les écrans, eux, se trouvent déjà.",
  partial: "La recherche se prépare encore : des résultats peuvent manquer.",
  range: (from: number, to: number, total: number) =>
    `${number(from)} à ${number(to)} sur ${number(total)}`,
  pages: "Pages de résultats",
  page: (page: number) => `Page ${number(page)}`,
  previous: "Page précédente",
  next: "Page suivante",
  preview: "Aperçu",
  changed: "Modifiée",
  openRecord: "Ouvrir la fiche",
  openScreen: "Ouvrir l'écran",
  /** As written on the keyboard. */
  enter: "Entrée",
  escape: "Échap",
  keys: {
    choose: "choisir, l'aperçu suit",
    pageUp: "Page ↑",
    pageDown: "Page ↓",
    turn: "changer de page",
    open: "ouvrir",
    close: "fermer",
  },
};
