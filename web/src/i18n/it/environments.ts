import type { Texts } from "../index.ts";

const environments: Texts["environments"] = {
  title: "Ambienti",
  production: "Produzione",
  productionHelp: (connection) => `Dove lavora il suo team. Connessione: ${connection}.`,
  noVersion: "Senza versione",
  version: (number: number, name: string) => `v${number} · ${name}`,
  firstVersion: "Prime impostazioni",
  waiting: "In attesa di invio al repository git",
  why: "Conservare ogni versione delle impostazioni",
  whyHelp: "Colleghi un repository git: il CRM vi conserverà le versioni delle impostazioni. Serve per provare impostazioni a parte, senza toccare la produzione.",
  neverRecords: "Le aziende e i contatti non ci vanno mai.",
  link: "Collegare un repository git",
  editing: "Modificare il repository git",
  formHelp: "Crei un repository vuoto e privato su GitHub, GitLab o un altro servizio, poi una chiave di accesso che possa scriverci.",
  url: "Indirizzo del repository",
  urlExample: "Esempio: https://github.com/norelia/impostazioni-crm",
  key: "Chiave di accesso",
  keyHelp: "Non verrà mai più mostrata.",
  keyKept: "Lasci vuoto per mantenere quella salvata.",
  username: "Nome utente",
  usernameHelp: "Solo se il suo servizio ne chiede uno insieme alla chiave.",
  checkAndLink: "Verificare e collegare",
  checkAndSave: "Verificare e salvare",
  repository: "Repository git",
  checkedOn: (when) => `Verificato: ${when}.`,
  check: "Verificare",
  broken: "Il repository git non risponde più come previsto",
  workGoesOn: "Il suo team può continuare a lavorare.",
};

export default environments;
