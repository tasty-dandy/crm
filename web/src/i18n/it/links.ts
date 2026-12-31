/** The fields that lead to a record of another object. */
import type fr from "../fr/links.ts";

const links: typeof fr = {
  /** In the settings. */
  to: "Verso",
  pick: "Scegliere nel diagramma",
  picking: "Nel diagramma, faccia clic sull'oggetto a cui porta questo campo.",
  missing: "Manca un oggetto? Il suo modulo non è selezionato in «Ha bisogno di».",
  /** The guards of a link. */
  constraint: "Vincolo",
  constraintHelp: "La scheda scelta deve soddisfare questo guard. Altrimenti non si salva nulla.",
  noConstraint: "Nessuno",
  searchFilter: "Filtro di ricerca",
  searchFilterHelp: "La ricerca propone solo le schede che soddisfano questo guard. Non viene rifiutato nulla.",
  noSearchFilter: "Nessuno",
  chooseModules: "Scegliere i moduli necessari",
  saveAndReturn: "Salva e torna al campo",
  modulesSaved: "I moduli necessari sono salvati. Continui con il suo campo.",
  /** Of an object seen from that of another module. */
  elsewhere: "Questo oggetto viene da un altro modulo: si modifica nella sua pagina.",
  elsewhereShort: "Oggetto di un altro modulo",
  ofAnother: "di un altro modulo",

  /** In the records. */
  search: (name) => `Cerca in «${name}»`,
  noMatch: "Nessuna scheda corrisponde.",
  /** Until its name is known. */
  reading: "…",
  hidden: "Scheda che non può vedere",
  archived: (name) => `${name} (archiviato)`,
  archivedNote: "Archiviato",

  /** What comes with a module only leads to what comes with one. */
  delivered: "Si possono scegliere solo i dati forniti con il modulo.",
  noneDelivered: "Nessun dato fornito corrisponde.",
};
export default links;
