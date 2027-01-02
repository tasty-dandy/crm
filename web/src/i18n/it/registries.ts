/** Registries where modules take services written in Rust. */
import type { Texts } from "../index.ts";
import { plural } from "../words.ts";

const registries: Texts["registries"] = {
  title: "Registri",
  intro: "I moduli di tutte le aziende possono prendervi servizi in Rust. Niente viene da altrove.",
  add: "Autorizza un registro",
  none: "Nessun registro autorizzato",
  noneHelp:
    "Un registro è il luogo in cui gli sviluppatori pubblicano i loro servizi in Rust. Autorizzatene uno perché i moduli possano usarli.",
  address: "Indirizzo",
  access: "Accesso",
  usedBy: "Usato da",
  public: "Pubblico",
  keyKept: "Chiave salvata",
  withKey: "Con una chiave",
  services: (count) =>
    count === 0 ? "Nessun servizio" : plural(count, "servizio", "servizi"),
  silent: (count) =>
    plural(
      count,
      "azienda non risponde: i suoi servizi non sono contati.",
      "aziende non rispondono: i loro servizi non sono contati.",
    ),
  nameHelp: "Le aziende vedranno questo nome.",
  addressHelp:
    "Come ghcr.io/esempio. Può fermarsi a un account o a una cartella: nient'altro sarà accettato.",
  username: "Nome di accesso",
  key: "Chiave",
  keyHelp: "Basta una chiave che permetta solo di leggere. È cifrata e non sarà mai più mostrata.",
  keyStays: "Lasciare vuoto per conservare quella salvata.",
  test: "Prova",
  answers: "Il registro risponde.",
  accepts: "Il registro risponde e accetta la chiave.",
  remove: "Rimuovi",
  removing: (name) => `Rimuovere «${name}»?`,
  removingHelp: "Nessun modulo potrà più prendervi un servizio.",
  removeThis: "Rimuovi il registro",
  inUse: "Alcuni servizi vengono da questo registro: non può essere rimosso.",
  changes: "Che cosa è stato fatto",
  added: "Autorizzato",
  changed: (what) => `Modificato: ${what}`,
  removed: "Rimosso",
  parts: { name: "nome", address: "indirizzo", access: "accesso" },
  by: (name, when) => (name ? `da ${name}, ${when}` : when),
};

export default registries;
