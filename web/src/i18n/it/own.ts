import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const own: Texts["own"] = {
  kind: {
    edit: "Modifica la scheda",
    toEdit: "Per creare o modificare queste schede",
    archived: "Scheda archiviata.",
    nowArchived: "La scheda è ora archiviata.",
    nowRestored: "La scheda è stata ripristinata.",
    unknown: "Scheda non trovata",
    unknownHelp: "Verifichi l'indirizzo o cerchi la scheda nell'elenco.",
  },
  list: {
    search: "Cerca un nome",
    create: "Nuova scheda",
    noneArchived: "Nessuna scheda archiviata",
    seeArchived: "Vedi le schede archiviate",
    seeAll: "Torna all'elenco",
    welcome: "Ancora nessuna scheda",
    welcomeHelp: "Crei la prima. Basta un nome.",
    noMatch: "Nessuna scheda corrispondente",
    noMatchHelp: "Provi un altro nome o meno filtri.",
    count: (count) => plural(count, "scheda", "schede"),
  },
  archivedOf: (title) => `${title}: schede archiviate`,
  createdAt: "Creata il",
  updatedAt: "Modificata il",
  sorts: {
    name: "Nome, dalla A alla Z",
    nameBackwards: "Nome, dalla Z alla A",
    lastCreated: "Le ultime create",
    firstCreated: "Le prime create",
    lastUpdated: "Le ultime modificate",
  },

  create: "Crea la scheda",
  toCreate: "Per creare una scheda",
  askedForEach: (tenant) => `Richiesto da ${tenant} per ogni scheda.`,
  restLater: "Il resto si completa dopo, dalla scheda.",
};
export default own;
