/** What a person sees when an agent asks to work for them. */
import type { Texts } from "../index.ts";

const agents: Texts["agents"] = {
  title: "Autorizzare un agente",
  intro: "Lavorerà al Suo posto, entro il limite che Lei sceglie.",
  asks: (agent, tenant) => `${agent} chiede l'accesso a ${tenant}`,
  asksAny: (agent) => `${agent} chiede l'accesso al CRM`,
  you: (name) => `Il Suo account: ${name}.`,
  notYou: "Non è Lei?",
  returnsTo: "Tornerà all'indirizzo",
  ownName: (agent) => `«${agent}» è il nome che si dà da solo: controlli questo indirizzo.`,
  tenant: "Società",
  choose: "Scelga",
  production: (name) => `${name} (produzione)`,
  copyOf: (name, production) => `${name} (copia di ${production})`,
  newProfile: "Nuovo profilo",
  can: (agent) => `${agent} potrà:`,
  sight: "Vedrà solo le schede che vede Lei.",
  kept: "Questo profilo sarà salvato nel Suo spazio, e riutilizzabile.",
  allow: "Autorizza",
  saveAndAllow: "Salva e autorizza",
  refuse: "Rifiuta",
  notAllowed: (tenant) => `Il Suo ruolo non permette di collegare un agente a ${tenant}. Chieda a un amministratore.`,
  notAllowedAnywhere: "Nessuna delle Sue società Le permette di collegare un agente. Chieda a un amministratore.",
  goBack: (agent) => `Torna a ${agent}`,
  address: "Indirizzo da dare a un agente, come Claude",
  suspended: "Il Suo ruolo non Le permette più di collegare un agente. I Suoi agenti sono sospesi, e torneranno a funzionare se questo permesso Le viene restituito.",
  cutHelp: "Le sue chiamate saranno rifiutate subito. Una connessione interrotta non si ripristina: occorrerà collegare di nuovo l'agente.",
};

export default agents;
