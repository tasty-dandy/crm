/** Changing a view that connections read: whoever does it is told first. */
import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const readers: Texts["readers"] = {
  title: "Alcune connessioni leggono ciò che sta cambiando",
  removeColumn: (column) => `Togliere la colonna «${column}»?`,
  read: (count, view) =>
    `${plural(count, "connessione di questo ambiente ha letto", "connessioni di questo ambiente hanno letto")} la vista «${view}» negli ultimi 30 giorni.`,
  without: (connections, columns) => {
    const they = connections === 1 ? "Non riceverà più" : "Non riceveranno più";
    return columns.length === 1 ? `${they} questa colonna.` : `${they} queste colonne: ${columns.join(", ")}.`;
  },
  gone: (connections) =>
    connections === 1 ? "Non vi avrà più accesso." : "Non vi avranno più accesso.",
  onlyCount: "È mostrato solo quante sono: né i loro nomi, né i loro proprietari.",
  connection: "Connessione",
  lastRead: "Ultima lettura",
  saveAnyway: "Salvare comunque",
  losses: {
    column: (name) => `Colonna «${name}» tolta`,
    menu: "La pagina esce dal menu",
    list: "L'elenco esce dalla pagina",
    page: "La pagina viene eliminata",
    object: (name) => `L'oggetto «${name}» viene tolto`,
    module: (name) => `Il modulo «${name}» viene tolto`,
  },
  broken: "Alcune connessioni leggono viste che cambiano.",
  brokenHelp: "Non riceveranno più ciò che viene tolto. Avvisi i loro proprietari prima di applicare.",
  view: "Vista",
  whatChanges: "Cosa cambia",
  readBy: "Letta negli ultimi 30 giorni da",
  by: (count, names) =>
    names ? `${plural(count, "connessione", "connessioni")}: ${names}` : plural(count, "connessione", "connessioni"),
  applyAnyway: "Applicare comunque",
};

export default readers;
