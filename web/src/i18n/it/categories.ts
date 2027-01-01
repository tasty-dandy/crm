import type { Texts } from "../index.ts";

/** What the external contracts are for, common to the company. */
const texts: Texts["categories"] = {
  title: "Categorie di servizi",
  one: "Categoria",
  intro: "Una categoria dice a cosa serve un contratto esterno, come «Servizio SMS». Tutti i moduli dell'azienda condividono la stessa lista.",
  none: "Nessuna categoria",
  create: "Nuova categoria di servizi",
  submit: "Creare la categoria",
  renaming: (name: string) => `Rinominare «${name}»`,
  keyHelp: "Creata a partire dal nome in inglese. Non cambia mai.",
  choose: "Categoria (facoltativa)",
  without: "Senza categoria",
  missing: "Non è nella lista?",
  actions: "Azioni",
  noContract: "Nessuno",
  delete: "Eliminare la categoria",
  unused: "Nessun contratto ne fa parte.",
};

export default texts;
