import type { Texts } from "../index.ts";
import arrange from "./arrange.ts";
import pages from "./pages.ts";

const reports: Texts["reports"] = {
  title: "Report",
  customize: "Personalizzare",
  create: "Creare un report",
  createHelp:
    "Un report mostra le schede che soddisfano un guard, con le colonne che sceglie Lei.",
  none: "Nessun report per ora",
  noneHelp: "Un amministratore li crea per tutta l'azienda.",
  noneForYou: "Non Le è proposto nessun report: riguardano schede a cui non ha accesso.",
  unknown: "Questo report non esiste, oppure non vi ha accesso.",
  guard: (guard) => `Guard: ${guard}`,
  all: "Senza guard: tutte le schede",
  allowed: "che ha il diritto di vedere",
  empty: "Nessuna scheda da mostrare",
  emptyHelp: "Nessuna scheda che ha il diritto di vedere soddisfa questo guard:",
  emptyAll: "Non ha ancora il diritto di vedere nessuna di queste schede, oppure non ce ne sono.",
  sortBy: (column) => `Ordinare per «${column}»`,
  seenBy: "Tutti. Un report è proposto solo a chi ha il diritto di vedere le sue schede.",

  arrange: {
    ...pages.arrange,
    asItCame: "Nessun report è stato ancora collocato.",
    noLongerAsItCame: "Sono stati collocati dei report.",
    emptySection: "Aggiunga un report con «+»: ogni tabella collocata qui ne è uno.",
    noneSet: "Per ora nessuna tabella va qui. Ne crei una con «Nuovo widget».",
    refused: "Non sono tabelle",
    refusals: {
      ...arrange.refusals,
      report: "Un report è una tabella. Cambi la sua forma in «Tabella».",
    },
  },
};
export default reports;
