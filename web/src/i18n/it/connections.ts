/** The programs that work for the members of a company, for whoever manages them. */
import type { Texts } from "../index.ts";
import { number } from "../words.ts";

const connections: Texts["connections"] = {
  title: "Connessioni API",
  search: "Cerca un nome o una persona",
  anyKind: "Tutti i tipi",
  filters: { active: "Attive", suspended: "Sospese", ended: "Terminate", cut: "Interrotte", all: "Tutti gli stati" },
  owner: "Proprietario",
  count: (count) =>
    count === 1 ? "1 connessione" : `${count} connessioni`,
  none: "Nessuna connessione",
  noneHelp: (agent, key) =>
    `Gli agenti e le chiavi API dei Suoi membri appariranno qui. Per autorizzare qualcuno a crearne, spunti ${agent} o ${key} nel suo ruolo.`,
  openRoles: "Apri i ruoli",
  noMatch: "Nessuna connessione corrisponde",
  noMatchHelp: "Cerchi altro, o guardi anche quelle che non funzionano più.",
  seeAll: "Vedi tutte le connessioni",
  all: "Tutte le connessioni",
  gone: "Questa connessione non esiste",
  made: {
    key: (owner, day) =>
      `Chiave API di ${owner}, creata il ${day}.`,
    agent: (owner, day) =>
      `Agente di ${owner}, autorizzato il ${day}.`,
  },
  may: "Che cosa può fare",
  wouldDo: "Che cosa potrà fare",
  over: "Più niente: non funziona più.",
  suspended: (owner) =>
    `Il ruolo di ${owner} non permette più questo tipo di connessione. È sospesa, e riprenderà se questo permesso viene restituito.`,
  limited: (owner) =>
    `È il suo profilo di accesso, limitato dai permessi attuali di ${owner}. Solo il proprietario modifica questo profilo, nel suo spazio.`,
  cutHelp: (owner) =>
    `Questa connessione appartiene a ${owner}. Le sue chiamate saranno rifiutate subito, e non si ripristina.`,
  cutOn: (day, name) =>
    name ? `Interrotta il ${day} da ${name}.` : `Interrotta il ${day}.`,
  cutBy: (name) =>
    `da ${name}`,
  toOpen: "Per gestire le connessioni API",
  blocked: "Limite raggiunto",
  limit: "Limite di chiamate",
  perMinute: "Chiamate al minuto, per ogni connessione",
  limitHelp: (most) =>
    `Oltre, le chiamate sono rifiutate fino al minuto successivo. ${most} al massimo. Si applica subito, senza passare da un lotto.`,
  limitSaved: "Limite salvato.",
  refused: (count, time) =>
    count === 1
      ? `Il limite è stato superato oggi: 1 chiamata rifiutata, alle ${time}.`
      : `Il limite è stato superato oggi: ${number(count)} chiamate rifiutate, l'ultima alle ${time}.`,
};

export default connections;
